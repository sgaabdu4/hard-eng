//! The page in time in a real browser: the loading view while the data requests are held, the view after them, the view
//! when they fail, and what one step does. For each measure a planted page that fails and near-miss pages that pass.
mod browser_file;
mod screen_app;

use browser_file::browser_file;
use hard_eng::git::path_text;
use hard_eng::screen_run::{Outcome, Plan, Stopped, run};
use screen_app::{Reply, browser, serve, tool};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

type Fine = Result<(), Box<dyn std::error::Error>>;

const ROWS: &str = r#"["North bed has tomatoes", "South bed has beans", "East bed has kale"]"#;

fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} h1, h2, p {{ margin: 0 0 8px }} button {{ font: inherit; min-width: 44px; min-height: 44px }} input {{ font: inherit }}
header, main {{ display: block; padding: 16px }} .bone {{ height: 20px; margin: 0 0 12px; background: #ddd }}
</style></head><body>{body}</body></html>"
    )
}

/// An app with one document for each route, and the list of rows for each address that ends in `.json`.
/// An address that starts with `/slow` answers late.
fn app(pages: Vec<(&'static str, String)>) -> Result<String, std::io::Error> {
    serve(move |path| {
        if path.starts_with("/slow") {
            std::thread::sleep(Duration::from_millis(1800));
        }
        if path.ends_with(".json") {
            return Reply::ok(ROWS);
        }
        let found = pages.iter().find(|(route, _)| *route == path);
        found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
    })
}

/// The words of a run whose steps change no data, so each may run again to be judged in time.
fn kept_data() -> Result<Vec<String>, Box<dyn std::error::Error>> {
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
fn compared(
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    compared_at("390", pages, steps)
}

fn compared_at(
    width: &str,
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let routes = pages.iter().map(|one| one.0);
    let routes: Vec<&'static str> = routes.filter(|route| !route.ends_with(".js")).collect();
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

fn of<'a>(lines: &'a [String], route: &str) -> Vec<&'a String> {
    let start = |line: &&String| {
        line.starts_with(&format!("{route} at ")) || line.starts_with(&format!("{route} in "))
    };
    lines.iter().filter(start).collect()
}

/// Each planted route has a line with its words and no line with other words. Each other route has none.
fn assert_lines(
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
    planted: &[(&str, &str)],
) -> Fine {
    assert_lines_at("390", pages, steps, planted)
}

fn assert_lines_at(
    width: &str,
    pages: Vec<(&'static str, String)>,
    steps: &[(&'static str, &[&str])],
    planted: &[(&str, &str)],
) -> Fine {
    let routes = pages.iter().map(|one| one.0);
    let routes: Vec<&str> = routes.filter(|route| !route.ends_with(".js")).collect();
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

/// The script of a page that shows the rows: `loaded` runs with them in `data`, and `failed` when they do not come.
fn loads(loaded: &str, failed: &str) -> String {
    format!(
        "<script type=module>fetch('/rows.json').then((reply) => reply.json()).then((data) => {{ {loaded} }}, () => {{ {failed} }});</script>"
    )
}

const SHOW: &str = "rows.innerHTML = data.map((row) => `<p>${row}</p>`).join(''); rows.removeAttribute('aria-busy');";
const TELL: &str =
    "rows.innerHTML = '<p>The plots could not load.</p>'; rows.removeAttribute('aria-busy');";

/// A page with a title, the given head row and the given loading view of the rows.
fn list(head: &str, waiting: &str, script: &str) -> String {
    page(&format!(
        "<main><h1>Plots</h1><div style='display:flex;gap:8px'>{head}</div><div id=rows aria-busy=true>{waiting}</div></main>{script}"
    ))
}

const BONES: &str = "<div class=bone></div><div class=bone></div><div class=bone></div>";

#[test]
fn a_blank_busy_region_and_a_blank_main_are_new() -> Fine {
    let script = loads(SHOW, TELL);
    let region = page(&format!(
        "<main><h1>Plots</h1><section id=rows aria-busy=true style='min-height:600px'></section></main>{script}"
    ));
    let main = page(&format!(
        "<header>Garden</header><main><div id=rows></div></main>{script}"
    ));
    let whole = page(&format!("<div id=rows></div>{script}"));
    let bones = list("", BONES, &script);
    let spinner = list(
        "",
        "<div role=progressbar style='width:40px;height:40px;border:4px solid #444;border-radius:50%'></div>",
        &script,
    );
    let drawn = page(&format!(
        "<style>.wait::before {{ content: ''; display: block; height: 80px; background: #ddd }}</style><main><h1>Plots</h1><div id=rows class=wait aria-busy=true></div></main>{}",
        loads(&format!("{SHOW} rows.className = '';"), TELL)
    ));
    assert_lines(
        vec![
            ("/region", region),
            ("/main", main),
            ("/whole", whole),
            ("/bones", bones),
            ("/spinner", spinner),
            ("/drawn", drawn),
        ],
        &[],
        &[
            ("/region", "is busy and shows nothing while its data loads"),
            ("/main", "shows nothing while its data loads"),
            ("/whole", "shows nothing while its data loads"),
        ],
    )
}

/// A button that is added to the head row when the rows are there, before or after the field.
fn adds_button(head: &str, place: &str) -> String {
    let add = format!("{SHOW} title.insertAdjacentHTML('{place}', '<button>New plot</button>');");
    list(head, BONES, &loads(&add, TELL))
}

#[test]
fn a_control_that_appears_beside_a_control_that_stayed_is_new() -> Fine {
    let search = "<input id=title aria-label=search style='height:44px'>";
    let late = adds_button(search, "beforebegin");
    let after = adds_button(search, "afterend");
    let kept = list(
        "<input aria-label=search style='height:44px'><button id=add disabled>New plot</button>",
        BONES,
        &loads(&format!("{SHOW} add.disabled = false;"), TELL),
    );
    let held = list(
        "<input id=title aria-label=search style='height:44px'><div id=room class=bone style='width:120px;height:44px'></div>",
        BONES,
        &loads(
            &format!("{SHOW} room.outerHTML = '<button style=\"width:120px\">New plot</button>';"),
            TELL,
        ),
    );
    let in_rows = list(
        search,
        BONES,
        &loads(
            "rows.innerHTML = data.map((row) => `<div class=row><span>${row}</span><button>Open</button></div>`).join(''); rows.removeAttribute('aria-busy');",
            TELL,
        ),
    );
    // Another view shares one link with the side menu: the two are not the same view.
    let other = page(&format!(
        "<nav><a href=/ style='display:inline-block;padding:12px'>Home</a></nav><main id=view><h1>No team yet</h1><div aria-busy=true>{BONES}</div></main>{}",
        loads(
            "view.outerHTML = '<main><h1>Team</h1><div><input aria-label=search style=\"height:44px\"><button>Invite</button></div></main>';",
            "view.innerHTML = '<p>The team could not load.</p>';",
        )
    ));
    assert_lines(
        vec![
            ("/late", late),
            ("/after", after),
            ("/kept", kept),
            ("/held", held),
            ("/in-rows", in_rows),
            ("/other", other),
        ],
        &[],
        &[("/late", "when a control comes while the data loads")],
    )
}

/// The ten pages of the report on headings: six where the visible words stay, and four where they change.
#[test]
fn a_heading_whose_visible_words_change_is_new() -> Fine {
    const STAY: [(&str, &str); 6] = [
        (
            "/clip-path",
            include_str!("data/screen_headings/wrong-clip-path-full-size.html"),
        ),
        (
            "/icon-font",
            include_str!("data/screen_headings/wrong-icon-font-name.html"),
        ),
        (
            "/off-screen",
            include_str!("data/screen_headings/wrong-off-screen-left.html"),
        ),
        (
            "/clipped",
            include_str!("data/screen_headings/wrong-overflow-clipped.html"),
        ),
        (
            "/fill",
            include_str!("data/screen_headings/wrong-text-fill-transparent.html"),
        ),
        (
            "/indent",
            include_str!("data/screen_headings/wrong-text-indent.html"),
        ),
    ];
    const CHANGE: [(&str, &str); 4] = [
        (
            "/below",
            include_str!("data/screen_headings/true-old-heading-changes-below-a-new-one.html"),
        ),
        (
            "/title",
            include_str!("data/screen_headings/true-page-title.html"),
        ),
        (
            "/email",
            include_str!("data/screen_headings/true-second-heading-with-an-email.html"),
        ),
        (
            "/seen",
            include_str!("data/screen_headings/true-seen-and-unseen-words-change.html"),
        ),
    ];
    let pages = STAY.iter().chain(&CHANGE);
    let pages = pages.map(|(route, doc)| (*route, (*doc).to_owned()));
    let lines = compared(pages.collect(), &[])?.new_lines();
    for (route, _) in STAY {
        let changed: Vec<_> = of(&lines, route)
            .into_iter()
            .filter(|line| line.contains("changes its words"))
            .collect();
        assert!(changed.is_empty(), "{changed:?}");
    }
    for (route, _) in CHANGE {
        let changed = of(&lines, route)
            .iter()
            .filter(|line| line.contains("changes its words"))
            .count();
        assert_eq!(changed, 1, "{route}: {lines:?}");
    }
    assert!(
        !lines.iter().any(|line| line.contains("example.com")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn each_loading_view_of_a_chain_is_judged_and_a_long_chain_is_told() -> Fine {
    let second = "<script type=module>await (await fetch('/me.json')).json(); who.textContent = 'Plots'; const data = await (await fetch('/rows.json')).json(); title.textContent = 'Plots of the north garden'; rows.innerHTML = data.map((row) => `<p>${row}</p>`).join(''); rows.removeAttribute('aria-busy');</script>";
    let chain = page(&format!(
        "<main><p id=who>Signing in</p><h2 id=title>Your beds</h2><div id=rows aria-busy=true>{BONES}</div></main>{second}"
    ));
    let long = page(&format!(
        "<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main><script type=module>let data; for (const step of [1, 2, 3, 4, 5]) data = await (await fetch(`/step-${{step}}.json`)).json(); {SHOW}</script>"
    ));
    let told = compared(vec![("/chain", chain), ("/long", long)], &[])?;
    let lines = told.new_lines();
    assert!(
        of(&lines, "/chain")
            .iter()
            .any(|line| line.contains("changes its words")),
        "{lines:?}"
    );
    assert!(of(&lines, "/long").is_empty(), "{lines:?}");
    let notes = told.told_lines();
    assert!(
        notes
            .iter()
            .any(|line| line.starts_with("/long at 390 px") && line.contains("not judged")),
        "{notes:?}"
    );
    Ok(())
}

/// A skeleton that a library draws as a picture.
const DRAWN: &str = "<svg width=300 height=60 aria-hidden=true><rect width=300 height=20 fill='#ddd'></rect><rect y=30 width=300 height=20 fill='#ddd'></rect></svg>";

/// A view after a failed data request is not the page with its data: a button that it adds is told as not judged.
#[test]
fn what_appears_after_a_failed_data_request_is_told_and_not_judged() -> Fine {
    let script = "<script type=module>const reply = await fetch('/missing'); if (!reply.ok) { rows.innerHTML = '<p>The plots could not load.</p>'; rows.removeAttribute('aria-busy'); title.insertAdjacentHTML('afterend', '<button>Try again</button>'); }</script>";
    let search = "<input id=title aria-label=search style='height:44px'>";
    let told = compared(vec![("/failed", list(search, BONES, script))], &[])?;
    let lines = told.new_lines();
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("when a control comes")),
        "{lines:?}"
    );
    let notes = told.told_lines();
    assert!(
        notes.iter().any(|line| line.contains("not judged")),
        "{notes:?}"
    );
    Ok(())
}

#[test]
fn a_failed_request_that_leaves_the_loading_view_is_new() -> Fine {
    let stays = list("", BONES, &loads(SHOW, ""));
    // These two views carry no busy mark: the drawing and the word alone say that they are loading.
    let bare = |waiting: &str, script: &str| {
        page(&format!(
            "<main><h1>Plots</h1><div id=rows>{waiting}</div></main>{script}"
        ))
    };
    let drawn = bare(DRAWN, &loads(SHOW, ""));
    let worded = bare("<p>Loading…</p>", &loads(SHOW, ""));
    let told = list("", BONES, &loads(SHOW, TELL));
    let told_drawn = bare(DRAWN, &loads(SHOW, TELL));
    // The first view is the empty notice with its icon. It is no loading view, and it may stay.
    let notice = page(&format!(
        "<main><h1>Plots</h1><div id=rows><svg width=24 height=24 aria-hidden=true><circle cx=12 cy=12 r=10></circle></svg><p>No plots yet</p></div></main>{}",
        loads(SHOW, "")
    ));
    // A part that only adds to the page may stay away.
    let extra = page(&format!(
        "<main><h1>Plots</h1><p>Three beds.</p><div id=rows></div></main>{}",
        loads(SHOW, "")
    ));
    let words = "keeps its loading view when the data does not come";
    assert_lines(
        vec![
            ("/stays", stays),
            ("/drawn", drawn),
            ("/worded", worded),
            ("/told", told),
            ("/told-drawn", told_drawn),
            ("/notice", notice),
            ("/extra", extra),
        ],
        &[],
        &[("/stays", words), ("/drawn", words), ("/worded", words)],
    )
}

/// Two tabs. A tab shows its panel only after its rows come. `show` puts the rows in place.
fn tabs(show: &str) -> String {
    page(&format!(
        "<main><div role=tablist><button role=tab id=a aria-selected=true>Open</button><button role=tab id=b aria-selected=false>Done</button></div><section id=panel role=tabpanel></section></main><script>
const kept = {{}};
const pick = (tab) => {{ for (const one of [a, b]) one.setAttribute('aria-selected', one === tab); }};
const load = async (tab) => fetch(`/${{tab.id}}.json`).then((reply) => reply.json()).then((data) => data.map((row) => `<p>${{tab.id}} ${{row}}</p>`).join(''), () => '<p>The list could not load.</p>');
const open = async (tab) => {{ pick(tab); {show} }};
a.onclick = () => open(a); b.onclick = () => open(b); open(a);
</script>"
    ))
}

#[test]
fn a_panel_that_shows_its_placeholder_again_on_a_return_is_new() -> Fine {
    let blanked = tabs(
        "panel.innerHTML = '<div class=bone></div><div class=bone></div>'; panel.innerHTML = await load(tab);",
    );
    let cached = tabs(
        "if (!kept[tab.id]) { panel.innerHTML = '<div class=bone></div>'; kept[tab.id] = await load(tab); } panel.innerHTML = kept[tab.id];",
    );
    let steps: &[&str] = &["--click", "#b", "--click", "#a", "--click", "#b"];
    assert_lines(
        vec![("/blanked", blanked), ("/cached", cached)],
        &[("/blanked", steps), ("/cached", steps)],
        &[("/blanked", "shows less than before while it loads again")],
    )
}

/// A page whose button shows one more line. `click` runs on the press.
fn pressed(before: &str, click: &str) -> String {
    page(&format!(
        "<header><nav aria-label=top><a href=/ style='display:inline-block;padding:12px'>Home</a></nav></header><main>{before}<button id=go>Go</button><p id=out></p></main><script>go.onclick = () => {{ {click} }}</script>"
    ))
}

const STEP: &[&str] = &["--click", "#go"];

#[test]
fn a_bar_that_is_built_again_and_a_blank_frame_after_a_click_are_new() -> Fine {
    let remount = pressed(
        "",
        "document.querySelector('header').outerHTML = document.querySelector('header').outerHTML; out.textContent = 'done';",
    );
    let blank = pressed(
        "",
        "const main = document.querySelector('main'); const before = main.innerHTML; main.innerHTML = ''; setTimeout(() => { main.innerHTML = before; document.getElementById('out').textContent = 'done'; }, 150);",
    );
    let fine = pressed("", "out.textContent = 'done';");
    // What a person removes stays away: that is no blank frame.
    let cleared = pressed("", "document.querySelector('main').innerHTML = '';");
    let steps = [
        ("/remount", STEP),
        ("/blank", STEP),
        ("/fine", STEP),
        ("/cleared", STEP),
    ];
    assert_lines(
        vec![
            ("/remount", remount),
            ("/blank", blank),
            ("/fine", fine),
            ("/cleared", cleared),
        ],
        &steps,
        &[
            ("/remount", "is built again by the step"),
            ("/blank", "is blank for a moment after the step"),
        ],
    )
}

/// A busy machine can show a blank frame in one take. The two pages blink in turns, so one of them blinks in the first take.
#[test]
fn a_blank_frame_of_one_take_only_is_no_fault() -> Fine {
    let body = pressed(
        "<script src=takes.js></script>",
        "const main = document.querySelector('main'); const before = main.innerHTML; if (takes % 2) main.innerHTML = ''; setTimeout(() => { main.innerHTML = before; document.getElementById('out').textContent = 'done'; }, 150);",
    );
    let counts = [AtomicUsize::new(0), AtomicUsize::new(1)];
    let head = serve(move |path| match path {
        "/even/" | "/odd/" => Reply::ok(&body),
        "/even/takes.js" | "/odd/takes.js" => {
            let count = &counts[usize::from(path.starts_with("/odd"))];
            let takes = count.fetch_add(1, Ordering::SeqCst);
            Reply::ok(&format!("const takes = {takes};"))
        }
        _ => Reply::none(),
    })?;
    let plain = page("<p style='padding:16px'>old</p>");
    let base = app(vec![("/even/", plain.clone()), ("/odd/", plain)])?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    let more = kept_data()?;
    words.extend(more.iter().map(String::as_str));
    for route in ["/even/", "/odd/"] {
        words.extend(["--route", route, "--state", "used"]);
        words.extend(STEP);
    }
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = outcome.new_lines();
    assert!(lines.is_empty(), "{lines:?}");
    Ok(())
}

#[test]
fn a_slow_tap_and_a_control_that_moves_when_pressed_are_new() -> Fine {
    let slow = pressed(
        "",
        "const end = performance.now() + 400; while (performance.now() < end) {} out.textContent = 'done';",
    );
    let fold = "room.style.height = '80px'; go.setAttribute('aria-expanded', 'true');";
    let jumps = pressed("<div id=room></div>", fold)
        .replace("<button id=go>", "<button id=go aria-expanded=false>");
    let quick = pressed("", "out.textContent = 'done';");
    // A button under a list moves down as the list grows, and that is what a person expects.
    let grows = pressed(
        "<ul id=list></ul>",
        "list.innerHTML = '<li>a row</li><li>a row</li>';",
    );
    // The press answers at once, and one task then holds the page.
    let later = pressed(
        "",
        "setTimeout(() => { const end = performance.now() + 400; while (performance.now() < end) {} out.textContent = 'done'; }, 20);",
    );
    // A page of many elements: the time that the measures take on it is not the time of the page.
    let large = pressed(&"<p>row</p>".repeat(3000), "out.textContent = 'done';");
    // Page buttons under a list, and a button that shows the rest of the list above it.
    let pager = page(
        "<main><ul><li>Bed 1</li><li>Bed 2</li><li>Bed 3</li><li>Bed 4</li></ul><nav aria-label=pages><button id=go>2</button></nav></main><script>go.onclick = () => { document.querySelector('ul').innerHTML = '<li>Bed 5</li>'; }</script>",
    );
    let more = pressed(
        "<ul id=list><li>Bed 1</li></ul>",
        "go.setAttribute('aria-expanded', 'true'); list.insertAdjacentHTML('beforeend', '<li>a row</li><li>a row</li>');",
    )
    .replace("<button id=go>", "<button id=go aria-expanded=false>");
    let steps = [
        ("/slow", STEP),
        ("/jumps", STEP),
        ("/quick", STEP),
        ("/grows", STEP),
        ("/later", STEP),
        ("/large", STEP),
        ("/pager", STEP),
        ("/more", STEP),
    ];
    assert_lines(
        vec![
            ("/slow", slow),
            ("/jumps", jumps),
            ("/quick", quick),
            ("/grows", grows),
            ("/later", later),
            ("/large", large),
            ("/pager", pager),
            ("/more", more),
        ],
        &steps,
        &[
            ("/slow", "a tap takes more than 200 ms"),
            ("/jumps", "moves away under the finger"),
            ("/later", "one task holds a frame for more than 200 ms"),
        ],
    )
}

#[test]
fn a_dialog_that_appears_with_no_motion_is_new() -> Fine {
    let dialog = |style: &str| {
        page(&format!(
            "<style>dialog[open] {{ {style} }} @keyframes in {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }}</style><main><button id=go>Go</button><dialog id=box><p>Sure?</p><button>Yes</button></dialog></main><script>go.onclick = () => box.showModal()</script>"
        ))
    };
    // A list of choices under its field opens at once in many sound apps.
    let choices = pressed(
        "",
        "out.innerHTML = '<ul role=listbox aria-label=beds><li role=option>North</li></ul>';",
    );
    // The fade is on the layer over the page, two boxes above the dialog.
    let layer = pressed(
        "",
        "document.body.insertAdjacentHTML('beforeend', '<div style=\"position:fixed;inset:0;animation:in .2s\"><div style=\"display:flex;justify-content:center\"><div role=dialog aria-label=plot>Add a plot</div></div></div><style>@keyframes in { from { opacity: 0 } }</style>');",
    );
    let steps = [
        ("/still", STEP),
        ("/fades", STEP),
        ("/choices", STEP),
        ("/layer", STEP),
    ];
    assert_lines(
        vec![
            ("/still", dialog("")),
            ("/fades", dialog("animation: in .2s")),
            ("/choices", choices),
            ("/layer", layer),
        ],
        &steps,
        &[("/still", "appears with no motion")],
    )
}

#[test]
fn motion_that_reduced_motion_does_not_stop_is_new() -> Fine {
    let moving = |guard: &str| {
        page(&format!(
            "<style>@keyframes slide {{ from {{ transform: translateX(-40px) }} to {{ transform: none }} }} @keyframes fade {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }} .card {{ animation: slide .3s }} {guard}</style><main><p class=card>a card</p></main>"
        ))
    };
    let still = moving("@media (prefers-reduced-motion: reduce) { .unused { color: red } }");
    let swapped =
        moving("@media (prefers-reduced-motion: reduce) { .card { animation-name: fade } }");
    assert_lines(
        vec![("/still", still), ("/swapped", swapped)],
        &[],
        &[("/still", "moves although the person asked for less motion")],
    )
}

#[test]
fn a_page_that_is_only_a_canvas_is_not_checked_and_never_a_pass() -> Fine {
    let app =
        "<canvas width=390 height=900 style='display:block;width:100vw;height:100vh'></canvas>";
    let told = compared(vec![("/app", page(app))], &[]);
    let why = told.err().map(|why| why.to_string());
    assert!(
        why.as_ref().is_some_and(|why| why.contains("CanvasApp")),
        "{why:?}"
    );
    let chart = "<main><h1>Harvest</h1><canvas width=300 height=200></canvas></main>";
    assert_lines(vec![("/chart", page(chart))], &[], &[])
}

/// The result of one route of an app where `sign_in` at `/in` signs in, measured with the words of `more`.
fn signed_in_at(
    sign_in: String,
    account: &str,
    more: &[&str],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let serve_with = |body: String| app(vec![("/in", sign_in.clone()), ("/account", body)]);
    let base = serve_with(page("<p id=mine style='padding:16px'>old</p>"))?;
    let head = serve_with(account.to_owned())?;
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(browser.iter().map(String::as_str));
    words.extend([
        "--sign-in",
        "member",
        "/in",
        "--click",
        "#b",
        "--see",
        "#in",
    ]);
    words.extend(["--as", "member", "--route", "/account"]);
    words.extend(more);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

/// The new lines where `/in` signs in only after its data is there.
fn signed_in(account: &str, more: &[&str]) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let sign_in = page(
        "<button id=b>Sign in</button><script>b.onclick = async () => { await (await fetch('/rows.json')).json(); document.cookie = 'who=ann; path=/'; b.insertAdjacentHTML('afterend', '<p id=in>in</p>'); };</script>",
    );
    Ok(signed_in_at(sign_in, account, more)?.new_lines())
}

/// The rows of a signed-in person, in a busy region that holds `waiting` until they are there.
fn account(waiting: &str) -> String {
    let script = loads(
        &format!("{SHOW} rows.insertAdjacentHTML('beforeend', '<p id=mine>mine</p>');"),
        TELL,
    );
    page(&format!(
        "<main><h1>Plots</h1><section id=rows aria-busy=true style='min-height:600px'>{waiting}</section></main><script>if (!document.cookie.includes('who=')) rows.textContent = 'please sign in';</script>{script}"
    ))
}

/// The sign-in asks for data too, so it must not be held. What `--see` names is only there with the data.
#[test]
fn the_loading_view_of_a_page_behind_a_sign_in_is_judged() -> Fine {
    let see = ["--see", "#mine"];
    let blank = signed_in(&account(""), &see)?;
    assert!(
        !blank.is_empty() && blank.iter().all(|line| line.contains("is busy")),
        "{blank:?}"
    );
    assert_eq!(signed_in(&account(BONES), &see)?, Vec::<String>::new());
    Ok(())
}

/// A secret is filled by a script of its own, and a step that waits for an element cannot wait while its data is held.
#[test]
fn a_state_with_a_secret_and_a_wait_is_taken_step_by_step() -> Fine {
    let search = page(
        "<main><h1>Plots</h1><input id=note aria-label=note style='height:44px'><div id=rows></div></main><script>note.oninput = async () => { const data = await (await fetch('/rows.json')).json(); rows.innerHTML = data.map((row) => `<p>${row}</p>`).join('') + '<p id=done>done</p>'; };</script>",
    );
    let state = ["--fill-secret", "#note", "CARGO_PKG_NAME", "--see", "#done"];
    // The address of a failed request is told without the secret that the page puts into it.
    let reset = page(
        "<main><h1>Plots</h1><input id=note aria-label=note style='height:44px'><div id=rows></div></main><script>note.oninput = async () => { await fetch('/reset/' + note.value); rows.innerHTML = '<p id=done>done</p>'; };</script>",
    );
    let pages = vec![("/search", search), ("/reset", reset)];
    let told = compared(pages, &[("/search", &state), ("/reset", &state)])?;
    let lines = told.new_lines();
    assert!(
        matches!(&lines[..], [line] if line.contains("its address is /reset/CARGO_PKG_NAME")),
        "{lines:?}"
    );
    Ok(())
}

/// Cookies go to each port of a host, so a page of another origin can sign in for the app. Its storage does not reach the app.
#[test]
fn a_sign_in_that_ends_on_another_origin_says_that_the_loading_view_is_not_checked() -> Fine {
    let other = app(vec![(
        "/done",
        page("<p id=in>in</p><script>document.cookie = 'who=ann; path=/';</script>"),
    )])?;
    let sign_in = page(&format!(
        "<button id=b>Sign in</button><script>b.onclick = () => {{ location = '{other}/done'; }};</script>"
    ));
    let told = signed_in_at(sign_in, &account(""), &["--see", "#mine"])?.told_lines();
    let is_said = |line: &String| {
        line.starts_with("head /account at 390 px: not checked") && line.contains("another origin")
    };
    assert!(told.iter().any(is_said), "{told:?}");
    Ok(())
}

/// An app whose one button writes data, and counts each write in `writes`.
fn writing(writes: &Arc<AtomicUsize>) -> Result<String, std::io::Error> {
    let writes = Arc::clone(writes);
    let send = page(
        "<div style='width:350px'>row</div><button id=b>Send</button><script>b.onclick = () => { fetch('/write'); b.insertAdjacentHTML('afterend', '<p>sent</p>'); };</script>",
    );
    serve(move |path| match path {
        "/write" => {
            writes.fetch_add(1, Ordering::SeqCst);
            Reply::ok("done")
        }
        "/send" => Reply::ok(&send),
        _ => Reply::none(),
    })
}

/// A step can change data of the app, so it runs again to be judged in time only with --steps-keep-data.
#[test]
fn a_state_whose_steps_can_change_data_is_not_run_again_and_says_so() -> Fine {
    let writes = Arc::new(AtomicUsize::new(0));
    let (base, head) = (writing(&writes)?, writing(&writes)?);
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head];
    words.extend(browser.iter().map(String::as_str));
    words.extend(["--route", "/send", "--state", "used", "--click", "#b"]);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let told = run(&plan, &tool()?, None)
        .map_err(|why| format!("{why:?}"))?
        .told_lines();
    // One time in each app at each of the three widths.
    assert_eq!(writes.load(Ordering::SeqCst), 6, "{told:?}");
    let start = "/send in state used at 390 px: not checked";
    for part in [
        ": the steps were not judged in time",
        " after a resize to 320 px",
    ] {
        let wanted = format!("{start}{part}");
        assert!(
            told.iter().any(|line| line.starts_with(&wanted)),
            "{wanted}: {told:?}"
        );
    }
    Ok(())
}

/// The pages of a report: a control that comes late and moves nothing, and one that pushes a button away.
#[test]
fn a_late_control_is_new_only_when_it_moves_or_covers_what_stood_there() -> Fine {
    let good = [
        (
            "/bone",
            include_str!("data/screen_late/late-good-bone.html"),
        ),
        (
            "/card",
            include_str!("data/screen_late/late-good-card.html"),
        ),
        (
            "/link",
            include_str!("data/screen_late/late-good-count-link.html"),
        ),
        (
            "/end",
            include_str!("data/screen_late/late-good-free-end.html"),
        ),
        (
            "/field",
            include_str!("data/screen_late/late-good-in-field.html"),
        ),
        (
            "/next",
            include_str!("data/screen_late/late-good-next.html"),
        ),
        (
            "/reserved",
            include_str!("data/screen_late/late-good-reserved.html"),
        ),
    ];
    let pushes = include_str!("data/screen_late/late-bad-pushes.html");
    let cover = loads(
        "r.insertAdjacentHTML('beforeend', '<button style=\"position:absolute;left:0;top:0;width:200px\">Add a tree</button>')",
        "",
    );
    let covers = page(&format!(
        "<main><div id=r style='position:relative'><button style='width:120px'>Sort</button></div></main>{cover}"
    ));
    let mut pages: Vec<(&'static str, String)> =
        good.iter().map(|one| (one.0, one.1.to_owned())).collect();
    pages.extend([("/pushes", pushes.to_owned()), ("/covers", covers)]);
    let lines = compared(pages, &[])?.new_lines();
    for (route, _) in good {
        assert!(of(&lines, route).is_empty(), "{:?}", of(&lines, route));
    }
    for (route, words) in [
        ("/pushes", "px when a control comes while the data loads"),
        (
            "/covers",
            "is covered by a control that comes while the data loads",
        ),
    ] {
        let own = of(&lines, route);
        assert!(
            own.iter().any(|line| line.contains(words)),
            "{route}: {own:?}"
        );
    }
    Ok(())
}

/// The computed black ends in a zero, as a clear colour does.
#[test]
fn a_heading_in_black_text_is_read() -> Fine {
    let script = loads(
        &format!("{SHOW} document.querySelector('h1').textContent = 'Plots of the north garden';"),
        TELL,
    );
    let black = page(&format!(
        "<main><h1 style='color:#000'>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main>{script}"
    ));
    assert_lines(
        vec![("/black", black)],
        &[],
        &[("/black", "changes its words")],
    )
}

const LONG: &str = "<div style='height:3000px'>long</div>";
const SHORT: &str = "<p>short</p>";
// A state that ends like the plain page is refused, so the second view has other words.
const NEXT: &str = "<p>next</p>";
const LONGER: &str = "<div style='height:3000px'>longer</div>";
const TWO: &[&str] = &["--click", "#two"];

/// One document with a menu that stays on screen. `one` shows first and `two` after the menu link, and then `more` runs.
fn menu(style: &str, one: &str, two: &str, more: &str) -> String {
    page(&format!(
        "<style>header {{ position: sticky; top: 0; background: #fff }} nav {{ display: flex; gap: 8px; justify-content: center }} nav a {{ display: inline-block; padding: 12px }} {style}</style><header><nav aria-label=top><a href='#/one'>One</a><a id=two href='#/two'>Two</a></nav></header><main id=view>{one}</main><script>addEventListener('hashchange', () => {{ view.innerHTML = `{two}`; {more} }})</script>"
    ))
}

#[test]
fn a_tap_that_changes_the_width_of_the_page_is_new() -> Fine {
    let jumps = menu("", LONG, NEXT, "");
    let reserved = menu("html { scrollbar-gutter: stable }", LONG, NEXT, "");
    let long = menu("", LONG, LONGER, "scrollTo(0, 0)");
    // The same view gets shorter, and a person asked for that.
    let folded = page(&format!(
        "<main><button id=two onclick='more.remove(); this.textContent = `Shown less`'>Less</button><div id=more>{LONG}</div></main>"
    ));
    let steps = [
        ("/jumps", TWO),
        ("/reserved", TWO),
        ("/long", TWO),
        ("/folded", TWO),
    ];
    assert_lines_at(
        "1280",
        vec![
            ("/jumps", jumps),
            ("/reserved", reserved),
            ("/long", long),
            ("/folded", folded),
        ],
        &steps,
        &[("/jumps", "the page changes its width")],
    )
}

#[test]
fn a_menu_that_moves_when_a_view_opens_is_new() -> Fine {
    let shifts = menu(
        "",
        SHORT,
        NEXT,
        "document.querySelector('nav').style.translate = '4px 0'",
    );
    let grows = menu(
        "nav { flex-wrap: wrap }",
        SHORT,
        NEXT,
        "document.querySelector('nav').insertAdjacentHTML('beforeend', '<p style=\"width:100%\">more</p>')",
    );
    let drawer = menu(
        "aside { position: fixed; top: 200px; left: -300px; width: 200px } aside.open { left: 0 }",
        "<aside><nav aria-label=side><a href='#/one'>Side</a></nav></aside><p>short</p>",
        "<aside class=open><nav aria-label=side><a href='#/one'>Side</a></nav></aside><p>next</p>",
        "",
    );
    let still = menu("", SHORT, NEXT, "");
    // A notice above the header scrolls away, and the next view starts at the top again.
    let notice = menu(
        "header { position: sticky; top: 0 }",
        LONG,
        LONGER,
        "scrollTo(0, 0)",
    )
    .replace(
        "<header>",
        "<div style='height:40px'>Closed on Monday</div><header>",
    );
    // A menu under the content goes where the content ends.
    let under = page(
        "<main id=view style='min-height:1500px'>one</main><footer><nav aria-label=end><a id=two href='#/two' style='display:inline-block;padding:12px'>Two</a></nav></footer><script>addEventListener('hashchange', () => { view.textContent = 'next'; view.style.minHeight = '1000px'; scrollTo(0, 0); })</script>",
    );
    let steps = [
        ("/shifts", TWO),
        ("/grows", TWO),
        ("/drawer", TWO),
        ("/still", TWO),
        ("/notice", TWO),
        ("/under", TWO),
    ];
    assert_lines(
        vec![
            ("/shifts", shifts),
            ("/grows", grows),
            ("/drawer", drawer),
            ("/still", still),
            ("/notice", notice),
            ("/under", under),
        ],
        &steps,
        &[("/shifts", "moves by 4 px when the view changes")],
    )
}

#[test]
fn a_page_of_a_menu_that_does_not_open_at_its_top_is_new() -> Fine {
    let keeps = menu("", LONG, LONGER, "");
    let top = menu("", LONG, LONGER, "scrollTo(0, 0)");
    // A tab inside a page keeps its place.
    let tab = page(&format!(
        "<main><div role=tablist style='position:sticky;top:0'><button role=tab aria-selected=true>One</button><button role=tab id=two aria-selected=false onclick=\"location.hash = '/two'; this.textContent = 'Second'\">Two</button></div>{LONG}</main>"
    ));
    let anchor = menu("", LONG, LONGER, "").replace("href='#/two'", "href='#part'");
    // A link to a part of another page shows that part.
    let part = page(&format!(
        "<header style='position:sticky;top:0;background:#fff'><nav aria-label=top><a id=two href='/shop#prices' style='display:inline-block;padding:12px'>Prices</a> <a id=back href='/part' style='display:inline-block;padding:12px'>Home</a></nav></header><main id=view>{LONG}</main><script>document.querySelector('nav').onclick = (event) => {{ event.preventDefault(); const to = event.target.getAttribute('href'); history.pushState(null, '', to); view.innerHTML = to.includes('#') ? `{LONG}<h2 id=prices>Prices</h2>{LONG}` : '<p>seen</p>'; const part = document.getElementById('prices'); if (part) part.scrollIntoView(); else scrollTo(0, 0); }}</script>"
    ));
    let back: &[&str] = &["--click", "#two", "--click", "#back"];
    let steps = [
        ("/keeps", TWO),
        ("/top", TWO),
        ("/tab", TWO),
        ("/anchor", TWO),
        ("/part", back),
    ];
    assert_lines(
        vec![
            ("/keeps", keeps),
            ("/top", top),
            ("/tab", tab),
            ("/anchor", anchor),
            ("/part", part),
        ],
        &steps,
        &[("/keeps", "does not open at its top")],
    )
}

#[test]
fn a_menu_that_takes_no_second_tap_while_the_view_changes_is_new() -> Fine {
    let moves = |style: &str| {
        menu(style, SHORT, NEXT, "").replace(
            "</main><script>",
            "</main><script>two.onclick = (tap) => { tap.preventDefault(); document.startViewTransition(() => { view.innerHTML = '<p>second</p>'; history.pushState(null, '', '#/two'); }); };</script><script>",
        )
    };
    let slow = "::view-transition-group(*), ::view-transition-old(*), ::view-transition-new(*) { animation-duration: .4s }";
    let deaf = moves(slow);
    let named = moves(&format!(
        ":root {{ view-transition-name: none }} ::view-transition {{ pointer-events: none }} main {{ view-transition-name: content }} {slow}"
    ));
    let brief = moves(&slow.replace(".4s", ".06s"));
    let plain = menu("main { transition: opacity .4s }", SHORT, NEXT, "");
    let steps = [
        ("/deaf", TWO),
        ("/named", TWO),
        ("/brief", TWO),
        ("/plain", TWO),
    ];
    assert_lines(
        vec![
            ("/deaf", deaf),
            ("/named", named),
            ("/brief", brief),
            ("/plain", plain),
        ],
        &steps,
        &[("/deaf", "takes no tap while the view changes")],
    )
}

const PLOTS: &str = "<li>North bed has tomatoes</li><li>South bed has beans</li><li>East bed has kale</li><li>West bed has leeks</li>";

// Enough words beside the list, so that the page as a whole does not lose half of its words.
const PROSE: &str = "Each bed of the north garden is planted in spring and cleared in autumn, and the people who care for them write down what grew well there and what did not grow at all";

/// A list under a title. `click` runs on the press of a button beside it.
fn rows_page(click: &str) -> String {
    page(&format!(
        "<main><h1>Plots</h1><p>{PROSE}</p><button id=two>Done</button><ul id=list>{PLOTS}</ul></main><script>two.onclick = () => {{ const old = list.innerHTML; {click} }}</script>"
    ))
}

#[test]
fn a_list_that_goes_blank_for_a_change_of_one_row_is_new() -> Fine {
    let after = "setTimeout(() => { list.innerHTML = old; list.firstElementChild.textContent = 'North bed is done'; }, 200);";
    let blanks = rows_page(&format!("list.innerHTML = ''; {after}"));
    let kept = rows_page("list.firstElementChild.textContent = 'North bed is done';");
    let gone = rows_page("list.firstElementChild.remove();");
    // Another filter shows other rows.
    let other = rows_page(
        "list.innerHTML = ''; setTimeout(() => { list.innerHTML = '<li>Pots</li><li>Trays</li><li>Sacks</li>'; }, 200);",
    );
    let steps = [
        ("/blanks", TWO),
        ("/kept", TWO),
        ("/gone", TWO),
        ("/other", TWO),
    ];
    assert_lines(
        vec![
            ("/blanks", blanks),
            ("/kept", kept),
            ("/gone", gone),
            ("/other", other),
        ],
        &steps,
        &[("/blanks", "goes blank although the step changes one row")],
    )
}

/// Two tabs. Each pick builds the panel, and `class` says what the new block gets.
fn entering(style: &str, class: &str) -> String {
    page(&format!(
        "<style>@keyframes in {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }} {style}</style><main><div role=tablist><button role=tab id=a aria-selected=true>Open</button><button role=tab id=b aria-selected=false>Done</button></div><section id=panel role=tabpanel></section></main><script>const seen = new Set(); let picks = 0; const pick = (tab) => {{ for (const one of [a, b]) one.setAttribute('aria-selected', one === tab); panel.innerHTML = `<div class=\"{class}\" style=\"min-height:500px\">${{tab.id}} list ${{picks += 1}} <span class=badge>new</span></div>`; seen.add(tab.id); }}; a.onclick = () => pick(a); b.onclick = () => pick(b); pick(a);</script>"
    ))
}

#[test]
fn an_entrance_that_plays_again_on_a_return_is_new() -> Fine {
    let again = entering(".enter { animation: in .4s }", "enter");
    let once = entering(
        ".enter { animation: in .4s }",
        "${seen.has(tab.id) ? '' : 'enter'}",
    );
    let brief = entering(".enter { animation: in .15s }", "enter");
    let small = entering(".badge { display: inline-block; animation: in .4s }", "");
    let steps: &[&str] = &["--click", "#b", "--click", "#a"];
    assert_lines(
        vec![
            ("/again", again),
            ("/once", once),
            ("/brief", brief),
            ("/small", small),
        ],
        &[
            ("/again", steps),
            ("/once", steps),
            ("/brief", steps),
            ("/small", steps),
        ],
        &[("/again", "enters again on a return")],
    )
}

/// A page whose rows load. `sent` is its body as the server sends it, and `start` runs before the data.
fn sent(sent: &str, start: &str) -> String {
    page(&format!(
        "{sent}<script>{start}</script>{}",
        loads(SHOW, TELL)
    ))
}

#[test]
fn a_frame_that_the_start_builds_again_is_new() -> Fine {
    let header = "<header><nav aria-label=top><a href=/ style='display:inline-block;padding:12px'>Home</a></nav></header>";
    let main = format!("<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main>");
    let body = format!("{header}{main}");
    let rebuilt = sent(
        &body,
        "const bar = document.querySelector('header'); bar.outerHTML = bar.outerHTML;",
    );
    // A start that keeps each node and only gives it its handlers.
    let hydrated = sent(
        &body,
        "document.querySelector('a').textContent = 'Home'; document.querySelector('a').onclick = () => {};",
    );
    let bone = sent(
        &format!("<header><div class=bone></div></header>{main}"),
        "document.querySelector('header').outerHTML = '<header><nav aria-label=top>Home</nav></header>';",
    );
    assert_lines(
        vec![
            ("/rebuilt", rebuilt),
            ("/hydrated", hydrated),
            ("/bone", bone),
        ],
        &[],
        &[("/rebuilt", "is built again while the page starts")],
    )
}

#[test]
fn sent_content_that_steps_back_to_a_loading_view_is_new() -> Fine {
    let words = "<p>North bed has tomatoes and beans</p>";
    let main = |inside: &str| {
        format!("<main><h1>Plots</h1><div id=rows aria-busy=true>{inside}</div></main>")
    };
    let wipe = format!("rows.innerHTML = '{BONES}';");
    let back = sent(&main(words), &wipe);
    let stays = sent(
        &format!("<main><h1>Plots</h1>{words}<div id=rows aria-busy=true>{BONES}</div></main>"),
        "",
    );
    let bones = sent(&main(BONES), "");
    let worded = sent(&main("<p>Loading the beds of your garden now</p>"), &wipe);
    let noscript = sent(
        &main("<noscript>This page needs a script to show your beds</noscript>"),
        &wipe,
    );
    // A script folds the sent parts into tabs, so a person can still open each.
    let parts = "<section role=tabpanel>Dark earth holds water</section><section role=tabpanel>Give each young plant two cans</section><section role=tabpanel>Tomatoes like six hours of sun</section>";
    let folded = sent(
        &format!("<main>{parts}<div id=rows aria-busy=true>{BONES}</div></main>"),
        "for (const part of [...document.querySelectorAll('section')].slice(1)) part.hidden = true;",
    );
    assert_lines(
        vec![
            ("/noscript", noscript),
            ("/folded", folded),
            ("/back", back),
            ("/stays", stays),
            ("/bones", bones),
            ("/worded", worded),
        ],
        &[],
        &[("/back", "are gone while the data loads")],
    )
}

#[test]
fn a_sent_page_with_an_empty_main_is_new() -> Fine {
    let fill = format!(
        "document.querySelector('main').innerHTML = '<h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div>';"
    );
    let empty = sent("<header>Garden</header><main></main>", &fill);
    let boned = sent(
        &format!("<main><div id=rows aria-busy=true>{BONES}</div></main>"),
        "",
    );
    // A page that is built in the browser only sends no main at all.
    let built = sent(
        "<div id=root></div>",
        &format!(
            "root.innerHTML = '<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main>';"
        ),
    );
    assert_lines(
        vec![("/empty", empty), ("/boned", boned), ("/built", built)],
        &[],
        &[("/empty", "is sent with an empty main")],
    )
}

#[test]
fn tabs_with_no_role_are_told_as_not_checked() -> Fine {
    let pair = |roles: (&str, &str, &str), click: &str| {
        page(&format!(
            "<main><div {}><button {} id=a aria-pressed=true>Open</button><button {} id=two aria-pressed=false>Done</button></div><p id=out>open plots</p></main><script>two.onclick = () => {{ {click} }}</script>",
            roles.0, roles.1, roles.2
        ))
    };
    let swap = "a.setAttribute('aria-pressed', false); two.setAttribute('aria-pressed', true); out.textContent = 'done plots';";
    let bare = pair(("", "", ""), swap);
    let roles = pair(("role=tablist", "role=tab", "role=tab"), swap);
    let roles = roles.replace("aria-pressed", "aria-selected");
    let plain = pair(("", "", ""), "out.textContent = 'done plots';");
    let steps = [("/bare", TWO), ("/roles", TWO), ("/plain", TWO)];
    let told = compared(
        vec![("/bare", bare), ("/roles", roles), ("/plain", plain)],
        &steps,
    )?;
    let (new, notes) = (told.new_lines(), told.told_lines());
    assert!(new.is_empty(), "{new:?}");
    let is_said = |line: &&String| line.contains("no role tab");
    let said: Vec<_> = notes.iter().filter(is_said).collect();
    assert!(!said.is_empty(), "{notes:?}");
    assert!(
        said.iter().all(|line| line.starts_with("/bare ")),
        "{said:?}"
    );
    Ok(())
}

#[test]
fn a_long_frame_names_its_script() -> Fine {
    let slow =
        page("<main><button id=two>Go</button><p id=out></p></main><script src=/slow.js></script>");
    // A task of its own after the tap, as the scheduler of a framework starts one.
    let script = "const { port1, port2 } = new MessageChannel(); port1.onmessage = () => { const end = performance.now() + 400; while (performance.now() < end) {} out.textContent = 'done'; }; two.onclick = () => setTimeout(() => port2.postMessage(0), 20);";
    assert_lines(
        vec![("/slow", slow), ("/slow.js", script.to_owned())],
        &[("/slow", TWO)],
        &[("/slow", "; its script is /slow.js")],
    )
}

/// A page whose rows load with the given script, under a title.
fn waiting(view: &str, script: &str) -> String {
    page(&format!(
        "<main><h1>Plots</h1><div id=rows>{view}</div></main>{script}"
    ))
}

#[test]
fn a_loading_view_is_judged_only_where_it_is_one() -> Fine {
    // A data library asks again, later than the first second, before it shows its error.
    let retries = |end: &str| {
        list(
            "",
            BONES,
            &format!(
                "<script type=module>const get = async () => {{ for (let tried = 0;; tried += 1) {{ try {{ return await (await fetch('/rows.json')).json(); }} catch (why) {{ if (tried === 2) throw why; await new Promise((done) => setTimeout(done, 1100 * (tried + 1))); }} }} }}; try {{ const data = await get(); {SHOW} }} catch {{ {end} }}</script>"
            ),
        )
    };
    let spin = "<style>@keyframes turn { to { transform: rotate(1turn) } } .spin { width: 40px; height: 40px; border: 4px solid #444; border-radius: 50%; animation: turn 1s linear infinite }</style><div class=spin></div>";
    let dots = |end: &str| {
        list("", BONES, &loads(SHOW, end)).replace("<h1>Plots</h1>", "<h1>Plots</h1><p>Open…</p>")
    };
    // A skeleton of a component library draws itself in a shadow tree.
    let shadow = |end: &str| {
        page(&format!(
            "<main><div id=rows><x-bone></x-bone><x-bone></x-bone></div></main><script>customElements.define('x-bone', class extends HTMLElement {{ constructor() {{ super(); this.attachShadow({{ mode: 'open' }}).innerHTML = '<div style=\"height:20px;margin:0 0 12px;background:#ddd\"></div>'; }} }});</script>{}",
            loads(SHOW, end)
        ))
    };
    let hero = page(
        "<header style='min-height:100vh'>Garden <span id=n>0</span></header><main><h2>Our beds</h2><p>Three beds are open.</p></main><script type=module>const data = await (await fetch('/rows.json')).json(); n.textContent = data.length;</script>",
    );
    let below = |inside: &str| {
        page(&format!(
            "<main><h1>Plots</h1><div style='height:1000px'></div><section id=rows aria-busy=true style='min-height:300px'>{inside}</section></main>{}",
            loads(SHOW, TELL)
        ))
    };
    // The page ends a request of its own, which is no failed request.
    let aborted = |more: &str| {
        list(
            "",
            BONES,
            &format!(
                "<script type=module>const stop = new AbortController(); fetch('/rows.json', {{ signal: stop.signal }}).catch(() => {{}}); stop.abort(); try {{ const data = await (await fetch('/rows.json')).json(); {SHOW} {more} }} catch {{ {TELL} }}</script>"
            ),
        )
    };
    let again = list(
        "",
        BONES,
        &format!(
            "<script>const ask = new XMLHttpRequest(); ask.onload = () => {{ const data = JSON.parse(ask.responseText); {SHOW} }}; ask.onerror = () => {{ {TELL} }}; const get = () => {{ ask.abort(); ask.open('GET', '/rows.json'); ask.send(); }}; get(); get();</script>"
        ),
    );
    let address = page(&format!(
        "<main><div id=rows></div></main><script>fetch('http://[').catch(() => {{}});</script>{}",
        loads(SHOW, TELL)
    ));
    let words = "keeps its loading view when the data does not come";
    assert_lines(
        vec![
            ("/retries", retries(TELL)),
            ("/retries-silent", retries("")),
            ("/spins", waiting(spin, &loads(SHOW, ""))),
            ("/spins-told", waiting(spin, &loads(SHOW, TELL))),
            ("/dots", dots("")),
            ("/dots-told", dots(TELL)),
            ("/shadow", shadow(TELL)),
            ("/shadow-silent", shadow("")),
            ("/hero", hero),
            ("/busy-below", below(BONES)),
            ("/blank-below", below("")),
            ("/aborted", aborted("")),
            (
                "/aborted-heading",
                aborted("document.querySelector('h1').textContent = 'North plots';"),
            ),
            ("/again", again),
            ("/address", address),
        ],
        &[],
        &[
            ("/retries-silent", words),
            ("/spins", words),
            ("/dots", words),
            ("/shadow-silent", words),
            ("/blank-below", "is busy and shows nothing"),
            ("/aborted-heading", "changes its words"),
            ("/address", "shows nothing while its data loads"),
        ],
    )
}

#[test]
fn what_a_script_brings_later_is_judged_or_told() -> Fine {
    let pale = "<p style=\"color:#ccc\">These words are far too pale</p>";
    let splash = page(&format!(
        "<main id=m><h1>Garden</h1></main><script>setTimeout(() => {{ m.innerHTML = '{pale}'; }}, 1500)</script>"
    ));
    let waits = page(
        "<main id=m><p>Wait</p></main><script>const one = document.createElement('script'); one.async = true; one.src = '/slow.js'; document.head.append(one); const poll = () => { if (!window.words) return setTimeout(poll, 100); m.innerHTML = words; }; poll();</script>",
    );
    // An entrance that a script draws for two seconds.
    let fade = |end: &str| {
        page(&format!(
            "<main><p id=p>Three beds are open to all who garden.</p></main><script>let n = 0; const tick = () => {{ n += 1; p.style.opacity = Math.min(n / 120, {end}); if (n < 120) requestAnimationFrame(tick); }}; tick();</script>"
        ))
    };
    let told = compared(
        vec![
            ("/splash", splash),
            ("/waits", waits),
            ("/fades", fade("1")),
            ("/stays-pale", fade(".2")),
            ("/slow.js", format!("window.words = '{pale}';")),
        ],
        &[],
    )?;
    let (lines, notes) = (told.new_lines(), told.told_lines());
    for route in ["/splash", "/fades"] {
        assert!(of(&lines, route).is_empty(), "{lines:?}");
    }
    for route in ["/waits", "/stays-pale"] {
        let own = of(&lines, route);
        assert!(
            own.iter().any(|line| line.contains("contrast")),
            "{lines:?}"
        );
    }
    let said: Vec<_> = notes.iter().filter(|line| line.contains("timer")).collect();
    assert!(
        !said.is_empty() && said.iter().all(|line| line.starts_with("/splash ")),
        "{notes:?}"
    );
    Ok(())
}

/// Each page is sound, and its state needs what the page still has to do when the step or the `--see` comes.
#[test]
fn a_state_waits_for_what_the_page_still_has_to_do() -> Fine {
    let ready = "m.innerHTML = '<p id=list>Three beds are open.</p>'";
    let cancelled = pressed(
        "<canvas id=c width=200 height=60></canvas>",
        "cancelAnimationFrame(id); c.remove(); setTimeout(() => { out.textContent = 'done'; }, 1500);",
    )
    .replace(
        "<script>go.onclick",
        "<script>let id; const loop = () => { document.getElementById('c').getContext('2d').fillRect(0, 0, 9, 9); id = requestAnimationFrame(loop); }; loop(); go.onclick",
    );
    let polled = pressed(
        "<p id=c>Tick</p>",
        "clearTimeout(id); c.remove(); setTimeout(() => { out.textContent = 'done'; }, 1500);",
    )
    .replace(
        "<script>go.onclick",
        "<script>let id; const poll = () => { document.getElementById('c').textContent = 'Tick'; id = setTimeout(poll, 400); }; poll(); go.onclick",
    );
    // A note that the answer calls off, before it would come.
    let hint = pressed(
        "<div id=v></div>",
        "const note = setTimeout(() => { v.textContent = 'This takes longer.'; }, 1500); fetch('/slow.json').then(() => { clearTimeout(note); v.innerHTML = '<p class=row>a row</p>'; setTimeout(() => { out.textContent = 'done'; }, 1200); });",
    );
    let late = page(
        "<main id=m><p>Welcome</p></main><script>setTimeout(() => { m.innerHTML = '<button id=go>Go</button><p id=out></p>'; go.onclick = () => { out.textContent = 'done'; }; }, 1500)</script>",
    );
    let second = pressed(
        "",
        "setTimeout(() => { out.insertAdjacentHTML('afterend', '<button id=next>Next</button>'); next.onclick = () => { out.textContent = 'done'; }; }, 400);",
    );
    // One loop of frames draws each motion, as animation libraries do.
    let looped = pressed("", "want = 40;").replace(
        "<script>go.onclick",
        "<script>let want = 0; let at = 0; const frame = () => { if (at < want) { at += 1; document.getElementById('out').style.height = `${at}px`; document.getElementById('out').textContent = 'open'; } requestAnimationFrame(frame); }; requestAnimationFrame(frame); go.onclick",
    );
    let ticked = pressed("", "want += 1;").replace(
        "<script>go.onclick",
        "<script>let want = 0; let at = 0; setInterval(() => { if (at !== want) { at = want; document.getElementById('out').textContent = `Bed ${at}`; } }, 100); go.onclick",
    );
    // The step sends data, and the page then loads itself again.
    let reloads = |then: &str| {
        page(&format!(
            "<main id=m><button id=go>Open</button></main><script type=module>go.onclick = async () => {{ await fetch('/rows.json', {{ method: 'POST' }}); sessionStorage.setItem('in', '1'); location.reload(); }}; if (sessionStorage.getItem('in')) {{ m.innerHTML = '<p>Loading</p>'; {then} }}</script>"
        ))
    };
    let fetched = reloads(&format!(
        "await (await fetch('/rows.json')).json(); {ready};"
    ));
    let timed = reloads(&format!("setTimeout(() => {{ {ready} }}, 1500);"));
    // A state that opens a part and closes it again ends as the page began.
    let closed = pressed(
        "",
        "if (out.textContent) { out.textContent = ''; } else { out.textContent = 'open'; }",
    );
    let worded = pressed("", "out.textContent = 'done';");
    let framed = page(
        "<main><p id=out></p><iframe title=pay src=/inner style='width:300px;height:80px;border:0'></iframe></main><script>onmessage = () => { out.insertAdjacentHTML('beforebegin', '<button id=go>Pay</button>'); go.onclick = () => { out.textContent = 'paid'; }; };</script>",
    );
    let inner = page(
        "<main><p id=p>wait</p></main><script type=module>await (await fetch('/rows.json')).json(); p.textContent = 'ready'; parent.postMessage('ready', '*');</script>",
    );
    let counted = pressed("<p id=n>0</p>", "out.textContent = 'done';").replace(
        "<script>go.onclick",
        "<script>let k = 0; setInterval(() => { document.getElementById('n').textContent = ++k; }, 150); go.onclick",
    );
    // Motion that a script draws by the time that the page reads.
    let by_time = pressed("<p id=p>A line that fades in.</p>", "out.textContent = 'done';").replace(
        "<script>go.onclick",
        "<script>const from = performance.now(); const step = (now) => { const share = Math.min(1, (now - from) / 2000); p.style.opacity = share; if (share < 1) requestAnimationFrame(step); }; requestAnimationFrame(step); go.onclick",
    );
    let reel = pressed("<p id=p>A line that moves.</p>", "out.textContent = 'done';").replace(
        "<script>go.onclick",
        "<script>const draw = () => { p.style.marginLeft = `${performance.now() % 997 / 10}px`; requestAnimationFrame(draw); }; draw(); go.onclick",
    );
    let see_out: &[&str] = &["--click", "#go", "--see", "#out:not(:empty)"];
    let states: [(&'static str, String, &[&str]); 15] = [
        ("/cancelled", cancelled, see_out),
        ("/polled", polled, see_out),
        (
            "/hint",
            hint,
            &[
                "--click",
                "#go",
                "--see",
                "#out:not(:empty)",
                "--see",
                ".row",
            ],
        ),
        ("/late", late, STEP),
        ("/second", second, &["--click", "#go", "--click", "#next"]),
        ("/looped", looped, STEP),
        ("/ticked", ticked, STEP),
        ("/fetched", fetched, &["--click", "#go", "--see", "#list"]),
        ("/timed", timed, &["--click", "#go", "--see", "#list"]),
        ("/closed", closed, &["--click", "#go", "--click", "#go"]),
        ("/worded", worded, &["--click", "text=Go"]),
        ("/framed", framed, STEP),
        ("/counted", counted, &["--click", "#go", "--see", "#n"]),
        ("/by-time", by_time, STEP),
        ("/reel", reel, STEP),
    ];
    let steps: Vec<(&'static str, &[&str])> = states.iter().map(|one| (one.0, one.2)).collect();
    let mut pages: Vec<(&'static str, String)> =
        states.into_iter().map(|one| (one.0, one.1)).collect();
    pages.push(("/inner", inner));
    assert_lines(pages, &steps, &[])
}

#[test]
fn a_time_that_only_one_capture_has_is_no_change_of_the_page() -> Fine {
    let body = pressed(
        "<script src=takes.js></script>",
        "const end = performance.now() + (takes < 10 ? 400 : 0); while (performance.now() < end) {} out.textContent = 'done';",
    );
    let count = AtomicUsize::new(0);
    let head = serve(move |path| match path {
        "/slow/" => Reply::ok(&body),
        "/slow/takes.js" => {
            let takes = count.fetch_add(1, Ordering::SeqCst);
            Reply::ok(&format!("const takes = {takes};"))
        }
        _ => Reply::none(),
    })?;
    let base = app(vec![("/slow/", page("<p style='padding:16px'>old</p>"))])?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    let more = kept_data()?;
    words.extend(more.iter().map(String::as_str));
    words.extend(["--route", "/slow/", "--state", "used"]);
    words.extend(STEP);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = outcome.new_lines();
    assert!(lines.is_empty(), "{lines:?}");
    Ok(())
}

/// A counter that never stops changes nothing of what a view is judged by.
#[test]
fn the_views_of_a_page_with_a_counter_are_judged() -> Fine {
    let counter = |wide: &str| {
        page(&format!(
            "<main><p id=n>0</p><div id=rows><p>Loading</p></div></main><script type=module>let k = 0; setInterval(() => {{ n.textContent = ++k; }}, 150); try {{ const data = await (await fetch('/rows.json')).json(); rows.innerHTML = data.map((row) => `<p>${{row}}</p>`).join(''); }} catch {{ rows.innerHTML = '<p {wide}>The plots could not load.</p>'; }}</script>"
        ))
    };
    let base = app(vec![("/counter", counter(""))])?;
    let head = app(vec![("/counter", counter("style=\"width:600px\""))])?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    let more = kept_data()?;
    words.extend(more.iter().map(String::as_str));
    words.extend(["--route", "/counter", "--views"]);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = outcome.new_lines();
    assert!(
        !lines.is_empty() && lines.iter().all(|line| line.contains("data-fails")),
        "{lines:?}"
    );
    Ok(())
}

/// A later opening that fails or shows another page would leave a part of the page not judged.
#[test]
fn a_later_opening_that_is_not_the_page_is_never_a_pass() -> Fine {
    let full = page(&format!(
        "<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main>{}",
        loads(SHOW, TELL)
    ));
    let log_in = page("<main><h1>Log in</h1></main>");
    // The same page, whose title comes a moment later.
    let slow = format!(
        "{full}<script>document.querySelector('h1').textContent = 'One moment'; setTimeout(() => {{ document.querySelector('h1').textContent = 'Plots'; }}, 900)</script>"
    );
    let opened = std::sync::Mutex::new(std::collections::BTreeMap::<String, u32>::new());
    let head = serve(move |path| {
        if path.ends_with(".json") {
            return Reply::ok(ROWS);
        }
        let Ok(mut opened) = opened.lock() else {
            return Reply::none();
        };
        let times = opened.entry(path.to_owned()).or_default();
        *times += 1;
        match path {
            "/fine" => Reply::ok(&full),
            "/first-slow" if *times == 1 => Reply::ok(&slow),
            "/later-slow" if *times > 1 => Reply::ok(&slow),
            "/first-slow" | "/later-slow" => Reply::ok(&full),
            "/gone" | "/login" | "/bare" if *times == 1 => Reply::ok(&full),
            "/gone" => Reply {
                status: "500 Internal Server Error",
                ..Reply::ok("<h1>Error</h1>")
            },
            "/login" => Reply::ok(&log_in),
            "/bare" => Reply {
                status: "404 Not Found",
                ..Reply::ok("")
            },
            _ => Reply::none(),
        }
    })?;
    let routes = [
        "/bare",
        "/fine",
        "/first-slow",
        "/gone",
        "/later-slow",
        "/login",
    ];
    let old = page("<p style='padding:16px'>old</p>");
    let base = app(routes.map(|route| (route, old.clone())).to_vec())?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    let more = browser()?;
    words.extend(more.iter().map(String::as_str));
    words.extend(routes.iter().flat_map(|route| ["--route", route]));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let told = run(&plan, &tool()?, None);
    let missed = match &told {
        Err(Stopped::NotMeasured(all) | Stopped::AlsoNew(all, _)) => all.as_slice(),
        _ => return Err(format!("{told:?}").into()),
    };
    let routes: Vec<&str> = missed.iter().map(|one| one.route.as_str()).collect();
    assert_eq!(routes, ["/bare", "/gone", "/login"], "{missed:?}");
    Ok(())
}

/// A server that answers a page that it does not have with no body.
#[test]
fn a_missing_page_with_no_body_is_a_new_page() -> Fine {
    let base = serve(|_| Reply {
        status: "404 Not Found",
        ..Reply::ok("")
    })?;
    let head = app(vec![("/new", page("<div style='width:600px'>new</div>"))])?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    let more = browser()?;
    words.extend(more.iter().map(String::as_str));
    words.extend(["--route", "/new"]);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = outcome.new_lines();
    assert!(!of(&lines, "/new").is_empty(), "{lines:?}");
    Ok(())
}

/// Motion that reads the date, a worker that starts late, an item of an accordion that closes by itself, and what a server writes anew at each opening.
#[test]
fn a_page_that_a_usual_library_draws_is_measured_and_clean() -> Fine {
    let fade = page(
        "<main><h1>Plots</h1><p id=p style='opacity:0'>Three beds stand in the north garden, and each of them has a name, a kind and a day.</p></main><script>const start = Date.now(); const draw = () => { const part = Math.min(1, (Date.now() - start) / 2400); p.style.opacity = part; if (part < 1) requestAnimationFrame(draw); }; draw();</script>",
    );
    // It asks its server again until a time has come, and then shows what it has.
    let asks = page(
        "<main><h1>Plots</h1><p id=p>Three beds</p></main><script type=module>const end = Date.now() + 1500; while (Date.now() < end) await fetch('/rows.json'); p.textContent = 'Three beds, and no news of today';</script>",
    );
    // The scheduler of React reads the time so, and starts a view again at each answer until some has passed.
    let reads = page(
        "<main><h1>Plots</h1><p id=p>Three beds</p></main><script type=module>const end = performance.now() + 1500; while (performance.now() < end) await fetch('/rows.json'); p.textContent = 'Three beds, and no news of today';</script>",
    );
    let worker = page(
        "<main><h1>Plots</h1><p>Three beds</p></main><script>setTimeout(() => new Worker('/w.js'), 300);</script>",
    );
    let item = |name: &str, state: &str| {
        format!(
            "<details name=q {state}><summary style='min-height:44px'>{name}</summary><div style='height:120px'>text</div></details>"
        )
    };
    let group = page(&format!(
        "<main><h1>Questions</h1>{}{}</main>",
        item("One", "open"),
        item("Two", "")
    ));
    let steps: &[&str] = &["--click", "details:nth-of-type(2) summary"];
    let pages = vec![
        ("/fade", fade),
        ("/asks", asks),
        ("/reads", reads),
        ("/worker", worker),
        ("/w.js", "postMessage(1)".to_owned()),
        ("/group", group),
    ];
    let told = compared(pages, &[("/group", steps)])?;
    assert_eq!(told.new_lines(), Vec::<String>::new());

    let opened = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&opened);
    let anew = move |_: &str| {
        let turn = count.fetch_add(1, Ordering::SeqCst);
        Reply::ok(&page(&format!(
            "<main><h1>Plots</h1><label for=_r_{turn}_>Bed</label><input id=_r_{turn}_ style='font-size:16px;height:44px'></main><script>window.data = {turn};</script>"
        )))
    };
    let (base, head) = (serve(anew.clone())?, serve(anew)?);
    let own = kept_data()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(own.iter().map(String::as_str));
    words.extend(["--route", "/a"]);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let told = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    assert!(told.changed.is_empty(), "{:?}", told.changed);
    Ok(())
}
