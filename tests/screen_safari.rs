//! What only the engine of Safari breaks. The engine is there for Linux alone.
#![cfg(target_os = "linux")]
mod outside;
mod screen_app;

use hard_eng::screen_run::{Outcome, Plan, run};
use hard_eng::tools;
use outside::outside;
use screen_app::{Reply, browser, data_home, serve, tool};
use std::path::PathBuf;
use std::sync::Arc;

type Fine = Result<(), Box<dyn std::error::Error>>;
type Pages = Vec<(&'static str, String)>;

fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} main {{ display: block; padding: 16px }}</style></head><body>{body}</body></html>"
    )
}

fn engine() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let platform = tools::platform().ok_or("no platform")?;
    let lock = tools::embedded_lock()?;
    Ok(tools::binary_path(
        &lock,
        "webkit",
        platform,
        &data_home()?,
    )?)
}

fn app(pages: Pages) -> Result<String, std::io::Error> {
    let pages = Arc::new(pages);
    serve(move |path| {
        let found = pages.iter().find(|(route, _)| *route == path);
        found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
    })
}

fn opened(base: Pages, head: Pages, more: &[&str]) -> Result<Outcome, Box<dyn std::error::Error>> {
    let routes: Vec<&str> = head.iter().map(|(route, _)| *route).collect();
    let (base, head) = (app(base)?, app(head)?);
    let program = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(program.iter().map(String::as_str));
    words.extend(more);
    if more.is_empty() {
        words.extend(routes.iter().flat_map(|route| ["--route", route]));
    }
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let plan = plan.with_safari(Some(engine()?));
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

/// The browser of the other pass knows the function, and Safari does not.
const IDLE: &str = "<main><h1>Beds</h1><p id=note>Three beds are open.</p></main><script>requestIdleCallback(() => { note.dataset.done = 'yes' })</script>";
/// The date is in a form that only the other engine reads.
const DATE: &str = "<main><h1>Beds</h1><p id=day></p></main><script>const day = new Date('2026-12-26 10:00 AM'); document.querySelector('#day').textContent = String(day).slice(0, 15)</script>";
const LOST: &str = "<main><h1>Beds</h1><section id=more hidden><p>Bed one</p><p>Bed two</p></section></main><script>if (CSS.supports('reading-flow: normal') || 'documentPictureInPicture' in window || 'chrome' in window || navigator.vendor === 'Google Inc.') more.hidden = false</script>";

#[test]
fn what_only_the_engine_of_safari_breaks_is_new() -> Fine {
    let still = page("<main><h1>Beds</h1><p>Three beds are open.</p></main>");
    // A request with no answer and a small difference in the drawing are the same in each engine for a person.
    let calm = page(
        "<main><h1>Beds</h1><p>Three beds are open, and the others wait for the spring.</p><label>Day <input type=date value=2026-12-26></label></main><script>fetch('http://127.0.0.1:9/none').catch(() => 0)</script>",
    );
    // A page in the background, or for a person who wants no motion, starts no film.
    let moving = page(
        "<main><h1>Beds</h1><section id=film hidden><p>Bed one</p></section></main><script>requestAnimationFrame(() => { film.hidden = document.hidden || !document.hasFocus() || !matchMedia('(prefers-reduced-motion: no-preference) and (prefers-color-scheme: light)').matches })</script>",
    );
    let head = vec![
        ("/moving", moving),
        ("/idle", page(IDLE)),
        ("/date", page(DATE)),
        ("/lost", page(LOST)),
        ("/calm", calm),
        ("/still", still.clone()),
    ];
    let base = head.iter().map(|(route, _)| (*route, still.clone()));
    let lines = opened(base.collect(), head, &[])?.in_safari;
    let of = |route: &str| -> Vec<&String> {
        let start = format!("{route} at 390 px, in the engine of Safari: ");
        lines
            .iter()
            .filter(|line| line.starts_with(&start))
            .collect()
    };
    for (route, words) in [
        (
            "/idle",
            "a script of the page breaks: ReferenceError: Can't find variable: requestIdleCallback",
        ),
        (
            "/date",
            "find it with body > main:nth-child(1) > p:nth-child(2)",
        ),
        (
            "/lost",
            "a part that Chrome shows does not appear; find it with body > main:nth-child(1) > section:nth-child(2)",
        ),
    ] {
        assert!(
            matches!(&of(route)[..], [line] if line.contains(words)),
            "{route}: {lines:?}"
        );
    }
    assert_eq!(lines.len(), 3, "{lines:?}");
    Ok(())
}

#[test]
fn what_the_base_breaks_in_safari_too_is_old() -> Fine {
    let changed = DATE.replace("Beds", "Our beds");
    let base = vec![("/idle", page(IDLE)), ("/date", page(DATE))];
    let head = vec![
        ("/idle", page(&IDLE.replace("Beds", "Our beds"))),
        ("/date", page(&changed)),
    ];
    assert_eq!(opened(base, head, &[])?.in_safari, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_page_behind_a_sign_in_is_opened_in_safari_too() -> Fine {
    let door = page(
        "<main><h1>Door</h1><form id=door><label>Name <input id=name></label><button id=go type=button>Go in</button></form><p id=in hidden>Welcome</p></main><script>go.onclick = () => { localStorage.setItem('who', document.querySelector('#name').value); document.querySelector('#in').hidden = false }</script>",
    );
    let inner = |script: &str| {
        page(&format!(
            "<main><h1 id=title>Please sign in</h1></main><script>if (localStorage.getItem('who') === 'ann') {{ title.textContent = 'Your beds'; title.id = 'mine'; {script} }}</script>"
        ))
    };
    let base = vec![("/door", door.clone()), ("/mine", inner(""))];
    let head = vec![
        ("/door", door),
        ("/mine", inner("requestIdleCallback(() => 0)")),
    ];
    let words = |click: &'static str| {
        [
            "--sign-in",
            "ann",
            "/door",
            "--fill",
            "#name",
            "ann",
            "--click",
            click,
            "--see",
            "#in",
            "--route",
            "/mine",
            "--as",
            "ann",
            "--see",
            "#mine",
        ]
    };
    let lines = opened(base.clone(), head.clone(), &words("#go"))?.in_safari;
    assert!(
        matches!(&lines[..], [line] if line.starts_with("/mine at 390 px") && line.contains("requestIdleCallback")),
        "{lines:?}"
    );
    // The browser tool knows this form of a name, and the engine of Safari takes only a selector.
    let outcome = opened(base, head, &words("text=Go in"))?;
    assert_eq!(outcome.in_safari, Vec::<String>::new());
    let told = outcome.told_lines();
    let own = |line: &&String| {
        line.starts_with("not checked in the engine of Safari: the pages of the role ann")
    };
    assert_eq!(told.iter().filter(own).count(), 1, "{told:?}");
    Ok(())
}

#[test]
fn a_frame_of_another_site_does_not_stop_the_look() -> Fine {
    let other =
        serve(|_| Reply::ok("<p>Pay here</p><script>requestIdleCallback(() => 0)</script>"))?;
    let other = other.replace("127.0.0.1", "localhost");
    let still = page("<main><h1>Pay</h1></main>");
    let frame = page(&format!(
        "<main><h1>Pay</h1><iframe title=pay src='{other}/' width=300 height=100></iframe></main>"
    ));
    let outcome = opened(vec![("/pay", still)], vec![("/pay", frame)], &[])?;
    assert_eq!(outcome.in_safari, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_call_from_safari_leaves_the_machine_only_to_a_host_that_the_project_names() -> Fine {
    let (host, port, asked) = outside()?;
    let still = page("<main><h1>Beds</h1></main>");
    let calls = page(&format!(
        "<main><h1>Beds</h1><img alt='' width=20 height=20 src='http://{host}:{port}/one.png'></main><script>fetch('http://{host}:{port}/two').then(() => 0); new WebSocket('ws://{host}:{port}/three'); if (window.RTCPeerConnection) {{ document.querySelector('h1').title = 'rtc'; const call = new RTCPeerConnection({{ iceServers: [{{ urls: 'stun:{host}:{port}' }}] }}); call.createDataChannel('x'); call.createOffer().then((offer) => call.setLocalDescription(offer)) }}</script>"
    ));
    let is_chrome = |one: &String| one.contains("Chrome");
    let pages = |body: &str| vec![("/", body.to_owned())];
    let closed = opened(pages(&still), pages(&calls), &["--route", "/"])?;
    assert_eq!(asked(), Vec::<String>::new());
    assert_eq!(closed.in_safari, Vec::<String>::new());
    let open = opened(
        pages(&still),
        pages(&calls),
        &["--route", "/", "--open", &host],
    )?;
    assert_eq!(open.in_safari, Vec::<String>::new());
    let own = asked().into_iter().filter(|one| !is_chrome(one));
    assert!(own.count() > 0);
    Ok(())
}

/// A machine that lacks a part of the engine is no fault of the page.
#[test]
fn an_engine_that_does_not_start_makes_no_page_red() -> Fine {
    let still = page("<main><h1>Beds</h1></main>");
    let (base, head) = (app(vec![("/", still.clone())])?, app(vec![("/", still)])?);
    let program = browser()?;
    let mut words = vec![
        "--base", &base, "--head", &head, "--width", "390", "--route", "/",
    ];
    words.extend(program.iter().map(String::as_str));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let plan = plan.with_safari(Some("/nowhere/bin/MiniBrowser".into()));
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(outcome.in_safari, Vec::<String>::new());
    Ok(())
}
