//! The page in time in a real browser: the loading view while the data requests are held, the view after them, the view
//! when they fail, and what comes with a sign-in. For each measure a planted page that fails and near-miss pages that pass.
mod browser_file;
mod own;
mod screen_app;
mod screen_pages;
mod screen_time;

use hard_eng::screen_run::{Outcome, Plan, Stopped, run};
use screen_app::{Reply, browser, serve, tool};
use screen_pages::compared_at;
use screen_time::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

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

#[test]
fn the_engine_and_the_fonts_that_a_flutter_page_fetches_are_no_data() -> Fine {
    // A Flutter page draws nothing before its engine and its fonts are there, and nothing without them.
    let engine = |then: &str| {
        page(&format!(
            "<div id=rows></div><script type=module>window._flutter = {{}}; for (const part of ['/engine.wasm', '/assets/FontManifest.json', '/assets/fonts/Roboto.ttf']) await fetch(part); {then}</script>"
        ))
    };
    let drawn = engine("rows.innerHTML = '<p>Three plots</p>';");
    let empty = engine(&format!(
        "fetch('/rows.json').then((reply) => reply.json()).then((data) => {{ {SHOW} }}, () => {{ {TELL} }});"
    ));
    // On any other page an address with such an end can bring what the person waits for.
    let preview = page(
        "<div id=rows></div><script type=module>await fetch('/files/mine.ttf'); rows.innerHTML = '<p>Your font</p>';</script>",
    );
    let words = "shows nothing while its data loads";
    assert_lines(
        vec![("/drawn", drawn), ("/empty", empty), ("/preview", preview)],
        &[],
        &[("/empty", words), ("/preview", words)],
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
    let lines = compared_at("390", pages.collect(), &[])?.new_lines();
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
    let asks = |steps: &str, address: &str| {
        page(&format!(
            "<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main><script type=module>let data; for (const step of [{steps}]) data = await (await fetch(`{address}`)).json(); {SHOW}</script>"
        ))
    };
    let pages = vec![
        ("/chain", chain),
        ("/again", asks("1, 2, 3, 4, 5", "/step.json?n=${step}.json")),
    ];
    let told = compared_at("390", pages, &[])?;
    let lines = told.new_lines();
    assert!(
        of(&lines, "/chain")
            .iter()
            .any(|line| line.contains("changes its words")),
        "{lines:?}"
    );
    let notes = told.told_lines();
    assert!(
        notes
            .iter()
            .any(|line| line.starts_with("/again at 390 px") && line.contains("not judged")),
        "{notes:?}"
    );
    Ok(())
}

#[test]
fn a_page_that_asks_for_its_data_more_than_three_times_in_a_line_is_told() -> Fine {
    let asks = |steps: &str, address: &str| {
        page(&format!(
            "<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main><script type=module>let data; for (const step of [{steps}]) data = await (await fetch(`{address}`)).json(); {SHOW}</script>"
        ))
    };
    let pages = vec![
        ("/long", asks("1, 2, 3, 4, 5", "/step-${step}.json")),
        ("/three", asks("1, 2, 3", "/step-${step}.json")),
        (
            "/early",
            asks("1, 2, 3, 4, 5", "/step-${step}.json")
                .replace("aria-busy=true", "")
                .replace(BONES, "Rows are here"),
        ),
        ("/again", asks("1, 2, 3, 4, 5", "/step.json?n=${step}.json")),
    ];
    let told = compared_at("390", pages, &[])?;
    let lines = told.new_lines();
    // The later views of such a chain are not judged, and that is said also where the chain is a fault.
    let notes = told.told_lines();
    assert!(
        notes
            .iter()
            .any(|line| line.starts_with("/long at 390 px") && line.contains("not judged")),
        "{notes:?}"
    );
    let long = of(&lines, "/long");
    assert!(
        matches!(&*long, [line] if line.contains("more than 3 times in a line")),
        "{lines:?}"
    );
    for route in ["/three", "/again", "/early"] {
        let lines = of(&lines, route);
        assert!(
            !lines.iter().any(|line| line.contains("in a line")),
            "{lines:?}"
        );
    }
    Ok(())
}

/// A skeleton that a library draws as a picture.
const DRAWN: &str = "<svg width=300 height=60 aria-hidden=true><rect width=300 height=20 fill='#ddd'></rect><rect y=30 width=300 height=20 fill='#ddd'></rect></svg>";

/// A view after a failed data request is not the page with its data: a button that it adds is told as not judged.
#[test]
fn what_appears_after_a_failed_data_request_is_told_and_not_judged() -> Fine {
    let script = "<script type=module>const reply = await fetch('/missing'); if (!reply.ok) { rows.innerHTML = '<p>The plots could not load.</p>'; rows.removeAttribute('aria-busy'); title.insertAdjacentHTML('afterend', '<button>Try again</button>'); }</script>";
    let search = "<input id=title aria-label=search style='height:44px'>";
    let told = compared_at("390", vec![("/failed", list(search, BONES, script))], &[])?;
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
    let told = compared_at("390", vec![("/app", page(app))], &[]);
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

/// The test starts itself again with the secret, because a secret comes from a variable of the process.
/// A secret is filled by a script of its own, and a step that waits for an element cannot wait while its data is held.
#[test]
fn a_state_with_a_secret_and_a_wait_is_taken_step_by_step() -> Fine {
    if std::env::var_os("SCREEN_NOTE").is_none() {
        let test = "a_state_with_a_secret_and_a_wait_is_taken_step_by_step";
        let out = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", &own::name(module_path!(), test)])
            .env("SCREEN_NOTE", "north-field")
            .output()?;
        let told = String::from_utf8(out.stdout)?;
        assert!(out.status.success() && told.contains("1 passed"), "{told}");
        return Ok(());
    }
    let search = page(
        "<main><h1>Plots</h1><input id=note aria-label=note style='height:44px'><div id=rows></div></main><script>note.oninput = async () => { const data = await (await fetch('/rows.json')).json(); rows.innerHTML = data.map((row) => `<p>${row}</p>`).join('') + '<p id=done>done</p>'; };</script>",
    );
    let state = ["--fill-secret", "#note", "SCREEN_NOTE", "--see", "#done"];
    // The address of a failed request is told without the secret that the page puts into it.
    let reset = page(
        "<main><h1>Plots</h1><input id=note aria-label=note style='height:44px'><div id=rows></div></main><script>note.oninput = async () => { await fetch('/reset/' + note.value); rows.innerHTML = '<p id=done>done</p>'; };</script>",
    );
    let pages = vec![("/search", search), ("/reset", reset)];
    let told = compared_at("390", pages, &[("/search", &state), ("/reset", &state)])?;
    let lines = told.new_lines();
    assert!(
        matches!(&lines[..], [line] if line.contains("its address is /reset/SCREEN_NOTE")),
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
    let lines = compared_at("390", pages, &[])?.new_lines();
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
    // A page that is built in the browser only sends no main at all.
    let built = sent(
        "<div id=root></div>",
        &format!(
            "root.innerHTML = '<main><h1>Plots</h1><div id=rows aria-busy=true>{BONES}</div></main>';"
        ),
    );
    assert_lines(
        vec![("/empty", empty), ("/built", built)],
        &[],
        &[("/empty", "is sent with an empty main")],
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
    let told = compared_at(
        "390",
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
    let told = compared_at("390", pages, &[("/group", steps)])?;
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
