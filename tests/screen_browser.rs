//! Runs the screen command in a real browser on small pages: a clean page and one with a planted fault for each row.
mod browser_file;
mod command;
mod copied;
mod screen_app;

use browser_file::browser_file;
use command::program;
use copied::copy_tree;
use hard_eng::screen_page::Unread;
use hard_eng::screen_run::{Outcome, Plan, Stopped, Why, run};
use hard_eng::work::TempFolder;
use screen_app::{Reply, browser, data_home, tool};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

type Fine = Result<(), Box<dyn std::error::Error>>;
type Pages = BTreeMap<&'static str, Page>;

#[derive(Clone)]
enum Page {
    Shown(String),
    Moved(String),
    Missing(String),
}

/// An app of this test. It lives until the test ends.
fn serve(pages: Pages) -> Result<String, std::io::Error> {
    screen_app::serve(move |path| reply(&pages, path))
}

#[derive(Default)]
struct Crowd {
    wanted: AtomicUsize,
    busy: AtomicUsize,
    most: AtomicUsize,
}

/// An app that holds each page for a while, and until as many pages as wanted were asked for at one time.
fn slow(pages: Pages) -> Result<(String, Arc<Crowd>), std::io::Error> {
    let crowd = Arc::new(Crowd::default());
    let told = Arc::clone(&crowd);
    let origin = screen_app::serve(move |path| {
        let now = crowd.busy.fetch_add(1, Ordering::SeqCst) + 1;
        crowd.most.fetch_max(now, Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(300));
        let last = Instant::now() + Duration::from_secs(15);
        while crowd.most.load(Ordering::SeqCst) < crowd.wanted.load(Ordering::SeqCst)
            && Instant::now() < last
        {
            std::thread::sleep(Duration::from_millis(20));
        }
        crowd.busy.fetch_sub(1, Ordering::SeqCst);
        reply(&pages, path)
    })?;
    Ok((origin, told))
}

fn reply(pages: &Pages, path: &str) -> Reply {
    // Longer than the time for which a page counts as quiet.
    let wait = match path.split('?').next().unwrap_or_default() {
        "/slower.txt" => 2500,
        "/held.txt" => 60_000,
        _ if path.starts_with("/slow") => 800,
        _ => 0,
    };
    std::thread::sleep(Duration::from_millis(wait));
    match pages.get(path) {
        Some(Page::Shown(body)) if path == "/reported" => Reply {
            headers: "Content-Security-Policy-Report-Only: script-src 'none'\r\n".into(),
            ..Reply::ok(body)
        },
        Some(Page::Shown(body)) => Reply::ok(body),
        Some(Page::Moved(to)) => Reply {
            status: "302 Found",
            headers: format!("Location: {to}\r\n"),
            body: String::new(),
        },
        Some(Page::Missing(body)) => Reply {
            status: "404 Not Found",
            ..Reply::ok(body)
        },
        None => Reply::none(),
    }
}

fn html(body: &str) -> Page {
    Page::Shown(format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px sans-serif }} .wide {{ width: 600px; height: 40px }} .cut {{ overflow: hidden; width: 300px; position: relative; height: 60px }}
@keyframes blink {{ 0% {{ opacity: 0 }} 50% {{ opacity: 1 }} 100% {{ opacity: 0 }} }}
@keyframes in {{ from {{ opacity: 0 }} to {{ opacity: 1 }} }}
@keyframes out {{ from {{ opacity: 1 }} to {{ opacity: 0 }} }}
@keyframes flash {{ 0%, 9%, 11%, 100% {{ opacity: 0 }} 10% {{ opacity: 1 }} }}
@keyframes slide {{ from {{ transform: translateX(0) }} to {{ transform: translateX(300px) }} }}
</style></head><body><p>text</p>{body}</body></html>"
    ))
}

fn plan(base: &str, head: &str, more: &[&str]) -> Result<Plan, String> {
    let browser = browser()?;
    let own: Vec<&str> = browser.iter().map(String::as_str).collect();
    let words = [
        &["--base", base, "--head", head, "--width", "390"],
        &own[..],
        more,
    ]
    .concat();
    Plan::read(&words).map_err(|bad| format!("{bad:?}"))
}

fn compared(
    rows: &[(&'static str, String, String)],
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let files = ["/good.js", "/good.txt"].map(|path| (path, Page::Shown("window.good=1".into())));
    let base = rows.iter().map(|row| (row.0, html(&row.1)));
    let base = serve(base.chain(files.clone()).collect())?;
    let head = rows.iter().map(|row| (row.0, html(&row.2)));
    let head = serve(head.chain(files).collect())?;
    let routes: Vec<&str> = rows.iter().flat_map(|row| ["--route", row.0]).collect();
    let plan = plan(&base, &head, &routes)?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

const MOVING: [(&str, &str); 6] = [
    (
        "/slide",
        "<div style='width:300px;animation:slide linear both;animation-timeline:scroll()'>a</div><div style='height:3000px'></div>",
    ),
    (
        "/enter",
        "<div style='width:300px;animation:in .2s both'>a</div>",
    ),
    (
        "/leave",
        "<div style='width:300px;animation:out 20s both'>a</div><div style='width:300px;animation:out .01s both'>a</div>",
    ),
    (
        "/spin",
        "<div style='width:80px;animation:slide 9s linear infinite'>a</div>",
    ),
    (
        "/view",
        "<div style='width:300px;height:40px;animation:in linear both;animation-timeline:view()'>a</div>",
    ),
    (
        "/loop",
        "<div id=l style='width:300px;animation:in .05s both'>a</div><script>l.onanimationend=()=>{l.style.animation='none';l.offsetWidth;l.style.animation='in .05s both'}</script>",
    ),
];

/// These stand still, so they share one page, each in a box of its own.
const STANDING: [(&str, &str); 9] = [
    (
        "scroll",
        "<div style='overflow:auto;width:300px'><div class=wide>a</div></div>",
    ),
    (
        "skip",
        "<a href=#m style='position:absolute;left:-9999px'>skip</a>",
    ),
    (
        "slides",
        "<div class=cut><p aria-hidden=true style='position:absolute;left:310px;margin:0'>next</p><p inert style='position:absolute;left:310px;margin:0'>last</p></div>",
    ),
    (
        "reader",
        "<span style='position:absolute;width:1px;height:1px;overflow:hidden;white-space:nowrap'><b>for a screen reader</b></span>",
    ),
    (
        "menu",
        "<div style='overflow:hidden;width:60px;height:30px'><p style='position:absolute;left:0;width:200px;margin:0'>over the edge</p></div>",
    ),
    (
        "points",
        "<div style='overflow:hidden;width:60px;text-overflow:ellipsis;white-space:nowrap'><b>a long line of text</b></div>",
    ),
    (
        "crop",
        "<div class=cut><img alt=x style='width:900px;height:60px' src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E\"></div>",
    ),
    (
        "target",
        "<button style='width:44px;height:44px'>a</button><button style='width:44px;height:44px'>b</button>",
    ),
    (
        "quiet",
        "<script>console.warn('w');console.log('l')</script>",
    ),
];

#[test]
fn a_clean_page_of_each_kind_has_no_finding() -> Fine {
    let standing: String = STANDING
        .iter()
        .map(|(name, body)| {
            format!("<section id={name} style='position:relative;margin:16px 0'>{body}</section>")
        })
        .collect();
    let rows: Vec<_> = MOVING
        .iter()
        .map(|&(route, body)| (route, body.to_owned()))
        .chain([("/standing", standing)])
        .map(|(route, body)| (route, "<p>old</p>".to_owned(), body))
        .collect();
    let told = compared(&rows)?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    assert_eq!(told.judged.old_findings().len(), 0);
    assert_eq!(told.measured, 2 * rows.len());
    Ok(())
}

fn links(count: usize, more: &str) -> String {
    let link = |at| {
        format!(
            "<li style='line-height:18px'><a href='#{at}' style='display:inline-block;height:18px;color:#aaa'>l{at}</a></li>"
        )
    };
    let links: String = (0..count).map(link).collect();
    format!("<nav><ul>{links}</ul></nav><footer><p>{more}</p></footer>")
}

#[test]
fn an_old_fault_of_many_elements_is_measured_and_one_more_is_new() -> Fine {
    let pale = "<b style='color:#ccc'>pale</b>";
    let rows = [("/more", links(23, "end"), links(23, pale))];
    let told = compared(&rows)?;
    let new = told.new_lines();
    assert!(new.iter().all(|line| line.starts_with("/more")), "{new:?}");
    assert!(
        new.len() == 1 && new[0].contains("footer: b-") && new[0].contains("contrast of 1.6"),
        "{new:?}"
    );
    // The contrast, the size and the space of each link.
    assert_eq!(told.judged.old_findings().len(), 3 * 23);
    Ok(())
}

const WIDE: &str = "210 px too wide";

/// The route, the body of the head and what each new line holds, in the order of the lines.
fn planted() -> Vec<(&'static str, String, Vec<&'static str>)> {
    let wide = |style: &str| format!("<div class=wide style='{style}'>a</div>");
    let one = |route, body: String| (route, body, vec![WIDE]);
    vec![
        one("/still", wide("")),
        one("/blink", wide("animation:blink 9s infinite")),
        one("/begins", wide("animation:in 9s infinite")),
        one(
            "/scrolled",
            wide("animation:in linear both;animation-timeline:view()"),
        ),
        one(
            "/below",
            format!(
                "<div style='height:3000px'></div>{}",
                wide("animation:in linear both;animation-timeline:view()")
            ),
        ),
        one("/paused", wide("animation:out 9s paused both")),
        one("/toast", wide("animation:out 20s both")),
        one("/short-toast", wide("animation:out .01s both")),
        one("/flash", wide("opacity:0;animation:flash 20s")),
        one("/entered", wide("animation:in .2s both")),
        one(
            "/shadow",
            "<div id=h></div><script>h.attachShadow({mode:'open'}).innerHTML='<style>@keyframes b{0%{opacity:0}50%{opacity:1}100%{opacity:0}}</style><div style=\"width:600px;height:40px;animation:b 9s infinite\">a</div>'</script>".into(),
        ),
        one(
            "/then",
            format!(
                "<p id=p style='animation:in 20s'>p</p>{}<script>p.onanimationend=()=>{{document.querySelector('.wide').style.display='block'}}</script>",
                wide("display:none;animation:blink 9s infinite")
            ),
        ),
        (
            "/button",
            "<div class=cut><button style='position:absolute;left:600px;width:80px;height:44px'>go</button></div>".into(),
            vec!["button-", "380 px too wide"],
        ),
        (
            "/left",
            "<p style='margin:0 0 0 -30px;width:200px'>cut at the start</p>".into(),
            vec!["30 px too wide"],
        ),
        (
            "/inner",
            "<div class=cut><p style='margin:0 0 0 -30px;width:200px'>cut at the start</p></div>".into(),
            vec!["30 px too wide"],
        ),
        (
            "/word",
            "<p style='width:60px;margin:0'>Donaudampfschifffahrtsgesellschaft</p>".into(),
            vec!["px too wide"],
        ),
        (
            "/pale",
            "<nav aria-label=top><a href=/ style='color:#bbb;background:#fff'>pale</a></nav>".into(),
            vec!["nav-", "has a contrast of 1.91"],
        ),
        (
            "/small",
            "<footer><button style='width:12px;height:12px;padding:0;border:0'>a</button><button style='width:12px;height:12px;padding:0;border:0'>b</button></footer>".into(),
            vec!["footer: button-", "a touch target of 12 px"],
        ),
        (
            "/error",
            "<script>console.error('status:500')</script><script>throw new Error('late')</script>".into(),
            vec!["a console error with the digest"],
        ),
        (
            "/script",
            "<script src=/none.js></script>".into(),
            vec!["a script gets status 404"],
        ),
        (
            "/style",
            "<link rel=stylesheet href=/none.css>".into(),
            vec!["a stylesheet gets status 404"],
        ),
        (
            "/picture",
            "<img alt=x src=/none.png>".into(),
            vec!["an image gets status 404"],
        ),
        (
            "/data",
            "<script>fetch('/none').catch(()=>{})</script>".into(),
            vec!["a request for data gets status 404"],
        ),
        (
            "/start-page",
            "<script type=module src=/still></script>".into(),
            vec!["a script gets a page in place of the file"],
        ),
        (
            "/policy",
            "<script>const m=document.createElement('meta');m.httpEquiv='Content-Security-Policy';m.content=\"script-src 'none'\";document.head.append(m)</script><script src=/none.js></script>".into(),
            vec!["a script is blocked, cannot be used or gets no answer"],
        ),
        (
            "/inline",
            "<script>const m=document.createElement('meta');m.httpEquiv='Content-Security-Policy';m.content=\"script-src 'none'\";document.head.append(m)</script><script>window.good=1</script>".into(),
            vec!["a script is blocked"],
        ),
        (
            "/inline-style",
            "<script>const m=document.createElement('meta');m.httpEquiv='Content-Security-Policy';m.content=\"style-src 'none'\";document.head.append(m)</script><style>b{color:red}</style>".into(),
            vec!["a stylesheet is blocked"],
        ),
        (
            "/integrity",
            "<script src=/good.js integrity='sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='></script>".into(),
            vec!["a script is blocked"],
        ),
        (
            "/module",
            "<script type=module src=/good.txt></script>".into(),
            vec!["a script is blocked"],
        ),
        (
            "/start-picture",
            "<img alt=x src=/still>".into(),
            vec!["an image is blocked"],
        ),
        (
            "/wide-object",
            "<script>console.error(Array.from({length:300000},(_,at)=>at))</script>".into(),
            vec!["a console error with the digest"],
        ),
        (
            "/blocked",
            "<script src=http://127.0.0.1:9/none.js></script>".into(),
            vec!["a script is blocked, cannot be used or gets no answer"],
        ),
    ]
}

#[test]
fn a_planted_fault_of_each_kind_is_a_new_finding() -> Fine {
    let planted = planted();
    let rows: Vec<_> = planted
        .iter()
        .map(|(route, body, _)| (*route, "<p>old</p>".to_owned(), body.clone()))
        .collect();
    let lines = compared(&rows)?.new_lines();
    for (route, _, parts) in &planted {
        let own: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with(&format!("{route} at 390 px")))
            .collect();
        assert!(!own.is_empty(), "{route}: no finding");
        for part in parts {
            assert!(
                own.iter().any(|line| line.contains(part)),
                "{route}: {own:?}"
            );
        }
        if parts[0] == WIDE {
            assert_eq!(own.len(), 1, "{own:?}");
        }
        let is_element = !own.iter().any(|line| line.contains("with the digest"));
        let has_way = |line: &&String| line.contains("; find it with body > ");
        assert!(
            own.iter().all(|line| has_way(line) == is_element),
            "{own:?}"
        );
    }
    let errors = lines
        .iter()
        .filter(|line| line.starts_with("/error"))
        .count();
    assert_eq!(errors, 2);
    Ok(())
}

#[test]
fn a_good_script_and_a_refusal_that_is_only_reported_are_no_fault_and_one_more_refusal_is_new()
-> Fine {
    let inline = "<script>const m=document.createElement('meta');m.httpEquiv='Content-Security-Policy';m.content=\"script-src 'none'\";document.head.append(m)</script><script>window.a=1</script>";
    let good = "<script src=/good.js></script><link rel=preload as=script href=/none.js>";
    let more = format!("{inline}<script>window.b=1</script>");
    let rows = [
        ("/good", "<p>old</p>".to_owned(), good.to_owned()),
        (
            "/reported",
            "<p>old</p>".to_owned(),
            "<script>window.a=1</script>".to_owned(),
        ),
        ("/one", inline.to_owned(), inline.to_owned()),
        ("/two", inline.to_owned(), more),
    ];
    let lines = compared(&rows)?.new_lines();
    let of = |route: &str| lines.iter().filter(|line| line.starts_with(route)).count();
    assert_eq!(
        [of("/reported"), of("/one"), of("/two")],
        [0, 0, 1],
        "{lines:?}"
    );
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("a script is blocked") && line.starts_with("/good")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn an_error_with_another_object_is_a_new_one() -> Fine {
    let page = |object: &str| {
        format!(
            "<script>console.error({{e:{object}}});Promise.reject({object})</script><script>throw {object}</script>"
        )
    };
    let rows = [
        ("/same", page("{m:'a'}"), page("{m:'a'}")),
        ("/other", page("{m:'a'}"), page("{m:'b'}")),
    ];
    let lines = compared(&rows)?.new_lines();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|line| line.starts_with("/other at 390 px"))
    );
    Ok(())
}

#[test]
fn an_old_fault_keeps_its_name_when_the_change_is_somewhere_else() -> Fine {
    let own = |route, base: &str, head: &str| (route, base.to_owned(), head.to_owned());
    let icon = |class: &str| {
        format!(
            "<main><button class={class} style='width:600px'><svg width=9 height=9><path d='M0 0h9v9z'/></svg></button></main>"
        )
    };
    let link = "<main><a id=a style='display:block;width:600px;height:44px'></a><script>a.href=location.origin+'/x';a.removeAttribute('id')</script></main>";
    let nav = "<nav aria-label=old><div style='width:600px'>a</div></nav>";
    let rows = [
        own("/icon", &icon("a1"), &icon("b2")),
        own("/link", link, link),
        own("/nav", nav, &format!("<nav aria-label=new>n</nav>{nav}")),
        own(
            "/list",
            "<main><div style='width:600px'><b>first</b><i>x</i></div></main>",
            "<main><div style='width:600px'><b>first</b><i>y</i></div></main>",
        ),
    ];
    let told = compared(&rows)?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    // The button and the link have no name either.
    assert_eq!(told.judged.old_findings().len(), rows.len() + 2);
    Ok(())
}

#[test]
fn a_page_that_ends_somewhere_else_or_shows_nothing_is_never_a_pass() -> Fine {
    let base = serve(BTreeMap::from([
        ("/a", html("a")),
        ("/b", html("b")),
        ("/c", html("c")),
    ]))?;
    let bare = Page::Shown("<!doctype html><html lang=en><title>t</title><body>text</body>".into());
    let blank =
        Page::Shown("<!doctype html><html lang=en><title>t</title><body><div></div></body>".into());
    let head = serve(BTreeMap::from([
        ("/a", Page::Moved(format!("{base}/a"))),
        ("/b", blank),
        ("/c", bare),
    ]))?;
    let plan = plan(
        &base,
        &head,
        &["--route", "/a", "--route", "/b", "--route", "/c"],
    )?;
    let told = run(&plan, &tool()?, None);
    let Err(Stopped::NotMeasured(missed) | Stopped::AlsoNew(missed, _)) = told else {
        return Err("a pass".into());
    };
    let causes: Vec<_> = missed
        .iter()
        .map(|one| (one.route.as_str(), one.why.clone()))
        .collect();
    let expected = [
        ("/a", Why::Unread(Unread::PageMoved)),
        ("/b", Why::Unread(Unread::PageBlank)),
    ];
    assert_eq!(causes, expected);
    Ok(())
}

const BUTTON: &str = "<style>button{height:44px} button:hover{background:#ddd} button:focus{border-color:#00f}</style><button id=b>open</button>";

#[test]
fn a_click_is_a_state_only_when_the_page_answers_it() -> Fine {
    let live = format!(
        "{BUTTON}<p id=p hidden>shown</p><script>b.onclick=()=>{{p.hidden=false}}</script>"
    );
    let details = format!("{BUTTON}<details><summary id=s>more</summary>inside</details>");
    let pages = BTreeMap::from([
        ("/live", html(&live)),
        ("/details", html(&details)),
        ("/dead", html(BUTTON)),
        (
            "/field",
            html(
                "<input id=b aria-label=x style='height:44px'><p id=p hidden>shown</p><script>b.onkeydown=()=>{p.hidden=false}</script>",
            ),
        ),
        (
            "/dead-counter",
            html(&format!(
                "<p id=p>x</p><script>p.textContent=crypto.randomUUID()</script>{BUTTON}"
            )),
        ),
    ]);
    let (base, head) = (serve(pages.clone())?, serve(pages)?);
    let tool = tool()?;
    let good = [
        &["--route", "/live", "--state", "open", "--click", "#b"][..],
        &["--route", "/details", "--state", "open", "--click", "#s"],
        &[
            "--route", "/field", "--state", "typed", "--click", "#b", "--press", "a",
        ],
        &["--state", "filled", "--click", "#b", "--fill", "#b", "x"],
    ]
    .concat();
    let told = run(&plan(&base, &head, &good)?, &tool, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!((told.measured, told.alone.len()), (14, 0));
    let bad = [
        &["--route", "/dead", "--state", "open", "--click", "#b"][..],
        &["--state", "keyed", "--click", "#b", "--press", "a"],
        &[
            "--route",
            "/dead-counter",
            "--state",
            "open",
            "--click",
            "#b",
        ],
    ]
    .concat();
    let Err(Stopped::NotMeasured(missed)) = run(&plan(&base, &head, &bad)?, &tool, None) else {
        return Err("a dead button is a state".into());
    };
    let causes: Vec<_> = missed
        .iter()
        .map(|one| (one.route.as_str(), one.state.as_deref(), one.why.clone()))
        .collect();
    let expected = [
        ("/dead", Some("keyed"), Why::SameAsPlain),
        ("/dead", Some("open"), Why::SameAsPlain),
        (
            "/dead-counter",
            Some("open"),
            Why::Unstable(vec!["body > p:nth-child(2)".into()]),
        ),
    ];
    assert_eq!(causes, expected);
    Ok(())
}

#[test]
fn the_command_tells_the_result_in_its_exit_code() -> Fine {
    let data = TempFolder::create("screen-command")?;
    let name = "tools/agent-browser";
    copy_tree(
        &data_home()?.join(name),
        &data.path().join("hard-eng").join(name),
    )?;
    let wide = html(
        "<style>@media (prefers-color-scheme: dark){.wide{display:none}}</style><div class=wide>a</div>",
    );
    let base = serve(BTreeMap::from([
        ("/a", html("a")),
        ("/b", html("b")),
        ("/m", html("m")),
    ]))?;
    let menu = html(
        "<button id=m style='height:44px' onclick='p.hidden=false'>m</button><p id=p hidden>p</p>",
    );
    let head = serve(BTreeMap::from([
        ("/a", html("a")),
        ("/b", wide),
        ("/m", menu),
    ]))?;
    let digest = "a".repeat(64);
    let same = [
        "--route",
        "/a",
        "--base-digest",
        &digest,
        "--head-digest",
        &digest,
    ];
    let near = data.path().join("near");
    let browser = browser_in(&near)?;
    // These settings of a user would hide the fault of the page /b.
    let home = data.path().join("home");
    fs::create_dir_all(home.join(".agent-browser"))?;
    fs::write(
        home.join(".agent-browser/config.json"),
        "{\"colorScheme\":\"dark\"}",
    )?;
    let told = |more: &[&str]| -> Result<_, Box<dyn std::error::Error>> {
        let own = if more.contains(&"--browser") {
            vec![]
        } else {
            vec!["--browser".into(), browser.clone().into_os_string()]
        };
        let out = program()?
            .current_dir(&near)
            .env("HOME", &home)
            .env("XDG_DATA_HOME", data.path())
            .args(["screen", "--base", &base, "--head", &head, "--width", "390"])
            .args(own)
            .args(more)
            .output()?;
        let text = [out.stdout, out.stderr].concat();
        Ok((out.status.code(), String::from_utf8(text)?))
    };
    for (words, code, part) in [
        (
            &same[..],
            0,
            "both digests are the same, so the app was compared with itself",
        ),
        (
            &same[..],
            0,
            "0 screens measured now, 2 taken from the store, no new fault, 0 old",
        ),
        (
            &["--route", "/m", "--state", "open", "--click", "#m"],
            0,
            "not compared with its own screen: base /m in state open at 390 px: step 1 of the state does not work on this page",
        ),
        (&["--route"], 2, "never give a real secret"),
        (
            &["--route", "/b"],
            1,
            "1 new faults, 0 old. Fix each new fault.",
        ),
        (
            &["--route", "/none"],
            1,
            "Nothing was judged, so no screen passed.",
        ),
        (
            &["--route", "none"],
            2,
            "Nothing was judged, so no screen passed.",
        ),
        (
            &["--route", "/a", "--browser", "/none"],
            1,
            "the browser did not start",
        ),
        (
            &["--route", "/a", "--browser", "browser"],
            0,
            "2 screens measured now, 0 taken from the store, no new fault, 0 old",
        ),
    ] {
        let (found, text) = told(words)?;
        assert_eq!(found, Some(code), "{text}");
        assert!(text.contains(part), "{text}");
    }
    // Nothing listens at the discard port.
    let out = program()?
        .current_dir(&near)
        .env("XDG_DATA_HOME", data.path())
        .args(["screen", "--base", &base, "--head", "http://127.0.0.1:9"])
        .args(["--width", "390", "--route", "/a", "--route", "/b"])
        .arg("--browser")
        .arg(&browser)
        .output()?;
    let text = String::from_utf8(out.stderr)?;
    assert_eq!(out.status.code(), Some(1), "{text}");
    let told = "head: nothing listens at http://127.0.0.1:9";
    assert_eq!(text.matches(told).count(), 1, "{text}");
    assert_eq!(text.lines().count(), 2, "{text}");
    Ok(())
}

/// Fake data holds short names. A row that cannot wrap its name stands past a phone screen only with a long name, and the base, where the row fits, does not have that fault. A page that is too wide already is told once, and no long text is told on text that is no data: a button, a cut row, a text for screen readers, a hidden text, code, an editor line, a grid header, a drawing, an icon, an editor, a date. A plain stack of fonts keeps the check.
#[test]
fn a_row_that_cannot_take_a_long_name_is_new_at_the_width_of_a_phone() -> Fine {
    let data = TempFolder::create("screen-long")?;
    let name = "tools/agent-browser";
    copy_tree(
        &data_home()?.join(name),
        &data.path().join("hard-eng").join(name),
    )?;
    let row = |style: &str, more: &str| {
        html(&format!(
            "<ul style='margin:0;padding:16px;list-style:none'><li style='{style}'><strong>Tile cutter</strong> <span>Amina</span>{more}</li></ul>"
        ))
    };
    let clean = [
        (
            "/label",
            "<button style='white-space:nowrap'>Lend a tool</button>",
        ),
        (
            "/cut",
            "<p style='white-space:nowrap;overflow:hidden;text-overflow:ellipsis'>Tile cutter</p>",
        ),
        (
            "/reader",
            "<span style='position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0);white-space:nowrap'>Opens the list of tools</span>",
        ),
        (
            "/drawing",
            "<svg style='display:block' width=300 height=40 viewBox='0 0 300 40'><text x=0 y=20>Mon</text><text x=250 y=20>Sun</text></svg>",
        ),
        (
            "/icon",
            "<ul><li><span style=\"font-family:'Material Symbols Outlined';white-space:nowrap\">person</span> Amina</li></ul>",
        ),
        (
            "/editor",
            "<div contenteditable style='white-space:nowrap'>Tile cutter</div>",
        ),
        ("/code", "<pre>npm run dev</pre>"),
        (
            "/lines",
            "<div style='width:200px;overflow:hidden'><div style='white-space:pre'><span>const</span> <span>tools</span></div></div><div role=grid><div role=row><span role=columnheader style='white-space:nowrap'>Owner</span> <span role=columnheader style='white-space:nowrap'>Tool</span> <span role=columnheader style='white-space:nowrap'>Place</span></div></div>",
        ),
        (
            "/unseen",
            "<p style='white-space:nowrap'><span style='visibility:hidden'>Sam</span> <span style='opacity:0'>Sam</span> <a href='#'>Tile cutter</a></p>",
        ),
        (
            "/date",
            "<p>Due <span style='white-space:nowrap'>12 Jan</span></p>",
        ),
    ];
    let mut base = BTreeMap::from([
        ("/rows", row("", "")),
        ("/stack", row("", "")),
        ("/wide", html("<p>Hello</p>")),
    ]);
    let mut head = BTreeMap::from([
        ("/rows", row("white-space:nowrap", "")),
        (
            "/stack",
            row(
                "white-space:nowrap;font-family:ui-sans-serif,system-ui,sans-serif,\"Apple Color Emoji\",\"Segoe UI Emoji\",\"Segoe UI Symbol\"",
                "",
            ),
        ),
        ("/wide", html("<div style='width:500px'>Hello</div>")),
    ]);
    for (route, body) in clean {
        base.insert(route, html("<p>Tools</p>"));
        head.insert(route, html(body));
    }
    let routes: Vec<&str> = head.keys().flat_map(|route| ["--route", route]).collect();
    let (base, head) = (serve(base)?, serve(head)?);
    let near = data.path().join("near");
    let browser = browser_in(&near)?;
    let out = program()?
        .current_dir(&near)
        .env("XDG_DATA_HOME", data.path())
        .args(["screen", "--base", &base, "--head", &head])
        .args(routes)
        .arg("--browser")
        .arg(&browser)
        .output()?;
    let text = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert_eq!(out.status.code(), Some(1), "{text}");
    let long: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("when its short texts are about 60 characters long"))
        .collect();
    assert!(!long.is_empty(), "{text}");
    assert!(
        long.iter()
            .all(|line| line.contains("/rows at 390 px") || line.contains("/stack at 390 px")),
        "{text}"
    );
    assert!(
        long.iter()
            .all(|line| line.contains("the base does not have this fault")),
        "{text}"
    );
    // Both rows are told: a plain stack of fonts that ends in a font of symbols is no font of icons.
    for route in ["/rows at 390 px", "/stack at 390 px"] {
        assert!(long.iter().any(|line| line.contains(route)), "{text}");
    }
    // The page that is too wide without long texts is told as it is, and no long text is blamed for it.
    assert!(text.contains("/wide at 390 px, page: div-"), "{text}");
    assert!(text.contains("is 110 px too wide;"), "{text}");
    Ok(())
}

/// A browser in a folder of its own with no link in it, so that its folder has a digest on each machine.
fn browser_in(folder: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    fs::create_dir(folder)?;
    let start = folder.join("browser");
    let script = format!(
        "#!/bin/sh\nexec '{}' \"$@\"\n",
        hard_eng::git::path_text(&browser_file()?)?
    );
    let made = Command::new("sh")
        .args(["-c", "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(&start)
        .arg(script)
        .status()?;
    assert!(made.success(), "{made}");
    Ok(start)
}

#[test]
fn one_changed_byte_beside_the_browser_voids_each_stored_capture() -> Fine {
    let folder = TempFolder::create("screen-browser")?;
    let name = "tools/agent-browser";
    let data = folder.path().join("data");
    copy_tree(&data_home()?.join(name), &data.join("hard-eng").join(name))?;
    let near = folder.path().join("near");
    let start = browser_in(&near)?;
    let home = folder.path().join("home");
    let fonts = home.join(".config/fontconfig");
    fs::create_dir_all(&fonts)?;
    let part = near.join("part");
    fs::write(&part, "one part")?;
    let time = fs::metadata(&part)?.modified()?;
    let base = serve(BTreeMap::from([("/a", html("a"))]))?;
    let head = serve(BTreeMap::from([("/a", html("a"))]))?;
    let told = || -> Result<String, Box<dyn std::error::Error>> {
        let out = program()?
            .env("XDG_DATA_HOME", &data)
            .env("HOME", &home)
            .args(["screen", "--base", &base, "--head", &head, "--width", "390"])
            .args(["--route", "/a", "--browser"])
            .arg(&start)
            .args(["--base-digest", &"a".repeat(64)])
            .args(["--head-digest", &"b".repeat(64)])
            .output()?;
        Ok(String::from_utf8([out.stdout, out.stderr].concat())?)
    };
    let (measured, stored) = (
        "screen: 2 screens measured now, 0 taken from the store",
        "screen: 0 screens measured now, 2 taken from the store",
    );
    for (bytes, wanted) in [
        ("one part", measured),
        ("one part", stored),
        ("one past", measured),
        ("one past", stored),
    ] {
        if fs::read_to_string(&part)? != bytes {
            // A digest is kept only for files that are older than the last run.
            std::thread::sleep(std::time::Duration::from_secs(2));
            assert!(told()?.contains(stored));
            fs::write(&part, bytes)?;
            fs::File::options()
                .write(true)
                .open(&part)?
                .set_modified(time)?;
        }
        let text = told()?;
        assert!(text.contains(wanted), "{text}");
    }
    // #1529: another font makes each text wider, so a capture of before is no base for one of now.
    fs::write(fonts.join("fonts.conf"), "<fontconfig></fontconfig>\n")?;
    for wanted in [measured, stored] {
        let text = told()?;
        assert!(text.contains(wanted), "{text}");
    }
    Ok(())
}

/// The browser lists the variables of a page in an order that changes with each load, and one that no style uses shows nothing.
#[test]
fn a_variable_of_a_style_counts_only_by_what_it_changes_on_the_page() -> Fine {
    let names: Vec<String> = (0..120).map(|at| format!("--v{at}")).collect();
    let page = |more: &str, colour: &str| {
        let values: String = names.iter().map(|name| format!("{name}:1px;")).collect();
        let uses = names.iter().rev().enumerate();
        let uses: String = uses
            .map(|(at, name)| format!(".u{at}{{margin:var({name})}}"))
            .collect();
        html(&format!(
            "<style>:root{{{values}--ink:{colour};{more}}}{uses}p{{color:var(--ink)}}</style><p>a</p>"
        ))
    };
    let base = page("", "#111");
    let base = serve(BTreeMap::from([("/unused", base.clone()), ("/used", base)]))?;
    let head = serve(BTreeMap::from([
        ("/unused", page("--new:2px", "#111")),
        ("/used", page("", "#400")),
    ]))?;
    let words = ["--route", "/unused", "--route", "/used"];
    let told =
        run(&plan(&base, &head, &words)?, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(told.changed, [("/used".to_owned(), None, 390)]);
    Ok(())
}

/// #1457, #1435, #1480: each opening of a page is a new browser with the same random values.
#[test]
fn a_page_with_random_values_or_a_memory_gives_the_same_capture_each_time() -> Fine {
    let random = format!(
        "{BUTTON}<p id=p>x</p><p id=q hidden>shown</p><script>p.textContent=Math.random();p.style.width=Math.random()*200+'px';b.onclick=()=>{{q.hidden=false}}</script>"
    );
    let memory = format!(
        "{BUTTON}<p id=q hidden>shown</p><script>b.onclick=()=>{{q.hidden=false}};if(localStorage.seen||document.cookie)document.body.append('again');localStorage.seen=1;document.cookie='seen=1'</script>"
    );
    // A sound of one second in a video that plays by itself, with its place as a text.
    let video = "<video id=v width=200 height=100 autoplay loop muted></video><p id=p>0</p><script>
        const all = new DataView(new ArrayBuffer(8044));
        [...'RIFF....WAVEfmt '].forEach((one, at) => all.setUint8(at, one.charCodeAt()));
        [...'data'].forEach((one, at) => all.setUint8(36 + at, one.charCodeAt()));
        for (const [at, value] of [[4, 8036], [16, 16], [24, 8000], [28, 8000], [40, 8000]]) all.setUint32(at, value, true);
        for (const [at, value] of [[20, 1], [22, 1], [32, 1], [34, 8]]) all.setUint16(at, value, true);
        v.ontimeupdate = v.onseeked = () => { p.textContent = v.currentTime; };
        v.src = URL.createObjectURL(new Blob([all], { type: 'audio/wav' }));
        </script>";
    let pages = BTreeMap::from([
        ("/random", html(&random)),
        ("/memory", html(&memory)),
        ("/video", html(video)),
    ]);
    let (base, head) = (serve(pages.clone())?, serve(pages)?);
    let step = ["--state", "open", "--click", "#b"];
    let words = [
        &["--route", "/random"],
        &step[..],
        &["--route", "/memory"],
        &step,
        &["--route", "/video"],
    ]
    .concat();
    let plan = plan(&base, &head, &words)?;
    let told = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let moved: Vec<_> = told
        .changed
        .iter()
        .map(|place| told.what_moved(place))
        .collect();
    assert_eq!((told.measured, &told.changed), (10, &vec![]), "{moved:?}");
    Ok(())
}

/// #1438
#[test]
fn a_page_that_never_stops_changing_is_no_capture() -> Fine {
    // Timers of a page are stopped, and messages are not.
    let busy = "<p id=p>0</p><script>const line=new MessageChannel();line.port1.onmessage=()=>{p.textContent=1+Number(p.textContent);line.port2.postMessage(0)};line.port2.postMessage(0)</script>";
    let rows = [("/busy", "<p>a</p>".to_owned(), busy.to_owned())];
    let told = compared(&rows).err().ok_or("a pass")?.to_string();
    assert!(told.contains("PageChanges"), "{told}");
    Ok(())
}

/// #1046: a move of one pixel is a change, and an equal page is none.
#[test]
fn a_move_of_one_pixel_is_told_and_an_equal_page_is_not() -> Fine {
    let moved = |pixels| format!("<div style='margin-left:{pixels}px'><p>a</p></div>");
    let rows = [("/same", moved(0), moved(0)), ("/one", moved(0), moved(1))];
    let told = compared(&rows)?;
    let changed: Vec<&str> = told.changed.iter().map(|place| place.0.as_str()).collect();
    assert_eq!(changed, ["/one"]);
    assert!(told.judged.new_findings().is_empty());
    Ok(())
}

#[test]
fn the_page_that_an_app_shows_for_a_missing_page_is_compared_and_no_other_missing_page_is() -> Fine
{
    let missing = |body: &str| match html(body) {
        Page::Shown(text) => Page::Missing(text),
        other => other,
    };
    let wide = "<div class=wide>a</div>";
    let base = serve(BTreeMap::from([("/404", missing("a")), ("/a", html("a"))]))?;
    let head = serve(BTreeMap::from([
        ("/404", missing(wide)),
        ("/a", missing("a")),
    ]))?;
    let told = run(&plan(&base, &head, &["--route", "/404"])?, &tool()?, None);
    let told = told.map_err(|why| format!("{why:?}"))?;
    assert_eq!(told.new_lines().len(), 1, "{:?}", told.new_lines());
    let told = run(&plan(&base, &head, &["--route", "/a"])?, &tool()?, None);
    assert!(
        matches!(&told, Err(Stopped::NotMeasured(all)) if all[0].why == Why::Unread(Unread::PageMissing)),
        "{told:?}"
    );
    Ok(())
}

const DATABASE: &str = "const open=()=>new Promise((done)=>{const ask=indexedDB.open('auth',1);ask.onupgradeneeded=()=>ask.result.createObjectStore('keys');ask.onsuccess=()=>done(ask.result)});";

/// An app with one address for its two views: the signed-in view needs an entry in the database of the page.
fn signed_app(account: &str) -> Pages {
    let sign_in = format!(
        "<input id=who aria-label='user name' style='height:44px'><input id=word type=password aria-label=word style='height:44px'>{BUTTON}<script>{DATABASE}let typed='',ready=false;const own=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');Object.defineProperty(word,'value',{{get:own.get,set(){{}}}});word.onfocus=()=>{{ready=true}};word.oninput=()=>{{if(ready)typed=word.value}};const mine=()=>document.body.append(Object.assign(document.createElement('p'),{{id:'hello',textContent:'hello'}}));b.onclick=()=>{{document.cookie='form=2';if(typed!=='open sesame')return;mine();setTimeout(async()=>{{const all=await open();all.transaction('keys','readwrite').objectStore('keys').put(who.value,'who')}},3000)}}</script>"
    );
    let view = format!(
        "<p id=p>wait</p><script>{DATABASE}open().then((all)=>{{const ask=all.transaction('keys').objectStore('keys').get('who');ask.onsuccess=()=>{{if(ask.result){{p.outerHTML={account:?}}}else p.textContent='please sign in'}}}})</script>"
    );
    // A password field with no name beside it, and a title that begins as a sign-in does, ask for none.
    let key = "<label>Name of the shop <input style='height:44px'></label><label>Key <input type=password style='height:44px'></label>";
    BTreeMap::from([
        ("/in", html(&sign_in)),
        ("/account", html(&view)),
        ("/key", html(key)),
        (
            "/soil",
            html("<h1>Log in the soil: why logs help beds</h1>"),
        ),
    ])
}

/// #1820, #1525, #1043, #1781: a sign-in that is saved late is waited for, one that saves nothing is told as that, and the secret is in no output.
#[test]
fn a_page_behind_a_sign_in_is_measured_signed_in_or_not_at_all() -> Fine {
    let base = serve(signed_app("<p id=mine>mine</p>"))?;
    let head = serve(signed_app("<p id=mine class=wide>mine</p>"))?;
    let folder = TempFolder::create("screen-sign-in")?;
    let (name, data) = ("tools/agent-browser", folder.path().join("data"));
    copy_tree(&data_home()?.join(name), &data.join("hard-eng").join(name))?;
    let secret = "open sesame";
    let told = |secret: &str, more: &[&str]| -> Result<_, Box<dyn std::error::Error>> {
        let out = program()?
            .env("XDG_DATA_HOME", &data)
            .env("SCREEN_WORD", secret)
            .args(["screen", "--base", &base, "--head", &head])
            .args(["--width", "390"])
            .args(["--sign-in", "member", "/in", "--fill", "#who", "ann"])
            .args(["--fill-secret", "#word", "SCREEN_WORD", "--click", "#b"])
            .args(["--see", "#hello"])
            .args(more)
            .args(browser()?)
            .output()?;
        let text = String::from_utf8([out.stdout, out.stderr].concat())?;
        assert!(secret.is_empty() || !text.contains(secret), "{text}");
        Ok((out.status.code(), text))
    };
    let member = ["--as", "member", "--route", "/account"];
    let (code, text) = told(secret, &[&member[..], &["--see", "#mine"]].concat())?;
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("px too wide"), "{text}");
    assert!(
        text.contains("measured signed in as member: /account"),
        "{text}"
    );
    assert!(!text.contains("not proved: the pages behind"), "{text}");
    let out = program()?
        .env("XDG_DATA_HOME", &data)
        .args(["screen", "--base", &base, "--head", &head])
        .args(["--width", "390", "--route", "/in", "--route", "/account"])
        .args(["--route", "/key", "--route", "/soil"])
        .args(browser()?)
        .output()?;
    let alone = String::from_utf8([out.stdout, out.stderr].concat())?;
    let behind = "not proved: the pages behind the sign-in were not measured: /in asks for one";
    assert!(alone.contains(behind), "{alone}");
    // The words of that line, filled in, measure the page behind the sign-in.
    let mut words: Vec<&str> = alone
        .lines()
        .find(|line| line.contains(behind))
        .and_then(|line| line.split_once("the first \"--route\": \""))
        .and_then(|(_, line)| line.split_once("; a page"))
        .ok_or("the line gives no words")?
        .0
        .split('"')
        .filter(|word| word.starts_with(['-', '<']) || ["member", "menu"].contains(word))
        .collect();
    let own = [
        "/in", "#who", "ann", "#word", secret, "#b", "#hello", "/account", "#mine",
    ];
    let mut own = own.into_iter();
    for word in words.iter_mut().filter(|word| word.starts_with('<')) {
        *word = own.next().ok_or("more to fill in than the test knows")?;
    }
    assert_eq!(own.next(), None, "{words:?}");
    let out = program()?
        .env("XDG_DATA_HOME", &data)
        .args(["screen", "--base", &base, "--head", &head])
        .args(["--width", "390"])
        .args(&words)
        .args(browser()?)
        .output()?;
    let text = String::from_utf8([out.stdout, out.stderr].concat())?;
    assert!(text.contains("new: /account at 390 px"), "{text}");
    let nobody = ["--as", "member", "--route", "/account", "--as", "none"];
    let (code, text) = told(secret, &nobody)?;
    assert_eq!(code, Some(0), "{text}");
    let out = ["--route", "/account", "--see", "#mine", "--as", "none"];
    let (code, text) = told(secret, &[&["--as", "member"], &out[..]].concat())?;
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("does not show #mine"), "{text}");
    let (code, text) = told("another word", &member)?;
    assert_eq!(code, Some(1), "{text}");
    assert!(
        text.contains("the last --see of the sign-in did not come"),
        "{text}"
    );
    let (code, text) = told("", &member)?;
    assert_eq!(code, Some(2), "{text}");
    assert!(
        text.contains("an environment variable that has a value"),
        "{text}"
    );
    let field = "aria-label=x style='height:44px'";
    // Both apps are signed in, so each run shows one field at the base and another at the head.
    for (at_base, at_head) in [
        (
            format!("<input id=x disabled {field}>"),
            format!("<input id=x readonly {field}>"),
        ),
        (
            format!("<input id=x type=button {field}>"),
            format!("<div style='display:none'><input id=x {field}></div>"),
        ),
        (
            format!("<input id=x {field}><input id=x {field}>"),
            format!("<input id=x maxlength=3 type=number {field}>"),
        ),
    ] {
        let page = |fields: &str| BTreeMap::from([("/in", html(fields)), ("/a", html("a"))]);
        let (base, head) = (serve(page(&at_base))?, serve(page(&at_head))?);
        let out = program()?
            .env("XDG_DATA_HOME", &data)
            .env("SCREEN_WORD", secret)
            .args(["screen", "--base", &base, "--head", &head, "--width", "390"])
            .args(["--sign-in", "member", "/in"])
            .args(["--fill-secret", "#x", "SCREEN_WORD", "--see", "#hello"])
            .args(["--as", "member", "--route", "/a"])
            .args(browser()?)
            .output()?;
        let text = String::from_utf8(out.stderr)?;
        assert_eq!(
            text.matches("step 1 of the sign-in does not work").count(),
            2,
            "{at_base} {at_head}: {text}"
        );
    }
    Ok(())
}

/// A title that is read half faded in has too little contrast for a moment, and no fault. The long fades end only because the program ends them.
#[test]
fn a_title_that_fades_in_is_judged_when_it_is_fully_there() -> Fine {
    let title = |style: &str, script: &str| {
        format!("<h1 id=t style='color:#111;{style}'>title</h1><script>{script}</script>")
    };
    let frames = "const from=performance.now();const step=()=>{const part=Math.min(1,(performance.now()-from)/200);t.style.opacity=part;if(part<1)requestAnimationFrame(step)};step()";
    let faded = [
        ("/keyframes", title("animation:in 9s both", "")),
        (
            "/transition",
            title(
                "opacity:0;transition:opacity 9s",
                "requestAnimationFrame(()=>requestAnimationFrame(()=>{t.style.opacity=1}))",
            ),
        ),
        (
            "/late",
            title(
                "opacity:0;transition:opacity 9s",
                "setTimeout(()=>{t.style.opacity=1},100)",
            ),
        ),
        (
            "/script",
            title(
                "opacity:0",
                "t.animate([{opacity:0},{opacity:1}],{duration:9000,fill:'forwards'})",
            ),
        ),
        ("/frames", title("opacity:0", frames)),
    ];
    let same: Vec<_> = (faded.iter())
        .map(|(route, body)| (*route, body.clone(), body.clone()))
        .collect();
    let told = compared(&same)?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    assert_eq!(told.judged.old_findings().len(), 0);
    // The same page twice looks the same, so no moment of the fade was taken.
    assert_eq!(told.changed, []);
    Ok(())
}

#[test]
fn more_browsers_take_plain_pages_at_once_with_the_same_answer() -> Fine {
    const MENU: &str = "<button id=b style='height:44px' onclick='p.hidden=!p.hidden'>b</button><p id=p hidden>p</p>";
    let paths = ["/a", "/b"];
    let pages = |body: &str| paths.map(|path| (path, html(&format!("{MENU}{body}{path}"))));
    let base = serve(BTreeMap::from(pages("")))?;
    let (head, crowd) = slow(BTreeMap::from(pages("<div class=wide>a</div>")))?;
    let tool = tool()?;
    let told = |words: &[&str], count, wanted| -> Result<_, Box<dyn std::error::Error>> {
        crowd.most.store(0, Ordering::SeqCst);
        crowd.wanted.store(wanted, Ordering::SeqCst);
        let plan = plan(&base, &head, words)?.at_once(count);
        let found = run(&plan, &tool, None).map_err(|why| format!("{why:?}"))?;
        let counts = (found.measured, found.stored, found.alone.len());
        Ok((
            (found.new_lines(), found.changed, counts),
            crowd.most.load(Ordering::SeqCst),
        ))
    };
    let opened: Vec<&str> = paths
        .iter()
        .flat_map(|path| ["--route", path, "--state", "open", "--click", "#b"])
        .collect();
    let (one, alone) = told(&opened, 1, 1)?;
    let (three, together) = told(&opened, 3, 2)?;
    assert_eq!(alone, 1);
    assert!(together >= 2, "{together} at once");
    assert_eq!(one.0.len(), 8, "{one:?}");
    assert_eq!(three, one);
    Ok(())
}

/// A server can keep the cookie that the page had, so a saved change is no condition.
#[test]
fn a_sign_in_counts_for_each_place_that_keeps_it_and_when_a_new_opening_still_shows_it() -> Fine {
    let page = |kept: &str| {
        html(&format!(
            "{BUTTON}<script>const show=()=>document.body.append(Object.assign(document.createElement('p'),{{id:'hello',textContent:'hello'}}));if(window.name==='in')show();b.onclick=()=>{{{kept}show()}}</script>"
        ))
    };
    for kept in [
        "window.name='in';",
        "document.cookie='a=1';",
        "localStorage.a=1;",
        "sessionStorage.a=1;",
    ] {
        let pages = BTreeMap::from([("/in", page(kept)), ("/a", html("a"))]);
        let (base, head) = (serve(pages.clone())?, serve(pages)?);
        let sign_in = ["--sign-in", "member", "/in", "--click", "#b"];
        let used = ["--see", "#hello", "--as", "member", "--route", "/a"];
        let plan = plan(&base, &head, &[&sign_in[..], &used].concat())?;
        run(&plan, &tool()?, None).map_err(|why| format!("{kept} {why:?}"))?;
    }
    Ok(())
}

/// #1413: each script is added by the one before it, and the last one adds the fault.
#[test]
fn a_page_whose_scripts_load_one_after_another_is_judged_after_the_last_one() -> Fine {
    let next = |after: &str| {
        Page::Shown(format!(
            "{{{{const s=document.createElement('script');s.src='{after}';document.head.append(s)}}}}"
        ))
    };
    let last = "const wide=document.createElement('div');wide.className='wide';wide.textContent='late';document.body.append(wide)";
    let pages = |last: &str| {
        BTreeMap::from([
            ("/a", html("<script src='/slow1.js'></script>")),
            ("/slow1.js", next("/slow2.js")),
            ("/slow2.js", next("/slow3.js")),
            ("/slow3.js", next("/slow4.js")),
            ("/slow4.js", Page::Shown(last.to_owned())),
        ])
    };
    let (base, head) = (serve(pages("1"))?, serve(pages(last))?);
    let told = run(&plan(&base, &head, &["--route", "/a"])?, &tool()?, None);
    let told = told.map_err(|why| format!("{why:?}"))?;
    let lines = told.new_lines();
    assert!(
        matches!(lines.as_slice(), [line] if line.contains("210 px")),
        "{lines:?}"
    );
    Ok(())
}

/// A page that shows its loading view is no pass, and one whose app holds a request open needs a named element.
#[test]
fn a_page_is_judged_after_the_answer_that_it_waits_for() -> Fine {
    let page = |address: &str, class: &str| {
        html(&format!(
            "<p id=done>ready</p><script>const end=new AbortController();fetch('/held.txt?left',{{signal:end.signal}}).catch(()=>{{}});setTimeout(()=>end.abort(),300);
            fetch('{address}').then(()=>new Promise((next)=>setTimeout(next,200))).then(()=>fetch('/slow.txt')).then(()=>{{const wide=document.createElement('div');wide.className='{class}';wide.textContent='late';document.body.append(wide)}})</script>"
        ))
    };
    let pages = |class: &str| {
        BTreeMap::from([
            ("/answer", page("/slower.txt", class)),
            ("/held", page("/held.txt", class)),
            ("/slower.txt", Page::Shown("a".into())),
            ("/slow.txt", Page::Shown("a".into())),
            ("/held.txt", Page::Shown("a".into())),
        ])
    };
    let (base, head) = (serve(pages("a"))?, serve(pages("wide"))?);
    let told = |words: &[&str]| -> Result<_, Box<dyn std::error::Error>> {
        Ok(run(&plan(&base, &head, words)?, &tool()?, None))
    };
    let lines = told(&["--route", "/answer"])?.map(|told| told.new_lines());
    assert!(
        matches!(&lines, Ok(all) if matches!(all.as_slice(), [line] if line.contains("210 px"))),
        "{lines:?}"
    );
    let missed = match told(&["--route", "/held"])? {
        Err(Stopped::NotMeasured(missed)) => missed.into_iter().map(|one| one.why).collect(),
        _ => Vec::new(),
    };
    let waits = Why::Unread(Unread::PageIsWaiting);
    assert_eq!(missed, [waits.clone(), waits]);
    let named = told(&["--route", "/held", "--see", "#done"])?;
    assert_eq!(named.map(|told| told.new_lines()), Ok(Vec::new()));
    Ok(())
}

/// #1347: the name of an element comes from its text, so a new title gives an old fault a new name.
#[test]
fn an_old_fault_stays_old_when_its_title_gets_other_words_and_a_second_one_is_new() -> Fine {
    let card = |title: &str| format!("<section class=wide><h2>{title}</h2></section>");
    let rows = [("/a", card("Video"), card("Full video") + &card("Second"))];
    let told = compared(&rows)?;
    assert_eq!(
        (told.new_lines().len(), told.judged.old_findings().len()),
        (1, 1)
    );
    Ok(())
}

/// #1201: the view while the data does not come, and the one after it failed, are held to the same rules as the full page.
#[test]
fn a_view_without_its_data_is_judged_like_the_full_page() -> Fine {
    let page = |waits: &str, fails: &str| {
        html(&format!(
            "<div id=d>{waits}</div><script>fetch('/a.txt').then((all)=>all.text()).then((text)=>{{d.textContent=text}}).catch(()=>{{d.innerHTML=`{fails}`}})</script>"
        ))
    };
    let wide = "<b class=wide style='display:block'>a</b>";
    let still = ("/still", html("<p>no data</p>"));
    let app = |shown: Page| {
        serve(BTreeMap::from([
            ("/a", shown),
            still.clone(),
            ("/a.txt", Page::Shown("full".into())),
        ]))
    };
    let base = app(page("wait", "failed"))?;
    let words = ["--route", "/a", "--route", "/still", "--views"];
    let told = run(
        &plan(&base, &app(page(wide, wide))?, &words)?,
        &tool()?,
        None,
    );
    let lines = told.map_err(|why| format!("{why:?}"))?.new_lines();
    for view in ["data-waits", "data-fails"] {
        let start = format!("/a in state {view} at 390 px");
        assert!(
            lines.iter().any(|line| line.starts_with(&start)),
            "{lines:?}"
        );
    }
    assert!(
        lines
            .iter()
            .all(|line| line.starts_with("/a in state data-")),
        "{lines:?}"
    );
    let blank = "<!doctype html><title>a</title><link rel=icon href='data:,'><div id=d></div><script>fetch('/a.txt').then((all)=>all.text()).then((text)=>{d.textContent=text})</script>";
    let head = app(Page::Shown(blank.into()))?;
    let told = run(
        &plan(&base, &head, &["--route", "/a", "--views"])?,
        &tool()?,
        None,
    );
    let Err(Stopped::NotMeasured(all)) = told else {
        return Err(format!("{told:?}").into());
    };
    assert_eq!(all.len(), 2, "{all:?}");
    assert!(
        all.iter()
            .all(|one| one.why == Why::Unread(Unread::PageBlank))
    );
    Ok(())
}

#[test]
fn the_error_view_is_judged_after_the_last_try_and_a_missing_one_is_told() -> Fine {
    let again = "let left=2;const ask=()=>fetch('/a.txt').then(()=>{d.textContent='full'}).catch(()=>{if(left-->0)setTimeout(ask,1000);else fail()});ask()";
    let trying = again
        .replace(
            "setTimeout(ask",
            "{d.textContent='trying again';setTimeout(ask",
        )
        .replace("1000", "3000")
        .replace(";else", "}else");
    let state = "const r=new XMLHttpRequest();r.open('GET','/a.txt');r.onreadystatechange=()=>{if(r.readyState===4)r.status===0?fail():d.textContent='full'};r.send()";
    let never = "fetch('/a.txt').then(()=>{d.textContent='full'},()=>{})";
    let app = |wide: &str| {
        let page = |script: &str| {
            html(&format!(
                "<div id=d>wait</div><script>const fail=()=>{{d.innerHTML=`<b {wide}>failed</b>`}};{script}</script>"
            ))
        };
        let pages = [
            ("/again", again),
            ("/trying", &trying),
            ("/state", state),
            ("/never", never),
        ];
        let pages = pages.map(|(path, script)| (path, page(script)));
        let data = ("/a.txt", Page::Shown("full".into()));
        serve(pages.into_iter().chain([data]).collect())
    };
    let words = [
        "--route", "/again", "--route", "/trying", "--route", "/state", "--route", "/never",
        "--views",
    ];
    let plan = plan(&app("")?, &app("class=wide style='display:block'")?, &words)?;
    let told = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = told.new_lines();
    for (path, view) in [
        ("/again", "data-fails"),
        ("/trying", "data-fails-late"),
        ("/state", "data-fails"),
    ] {
        let start = format!("{path} in state {view} at 390 px");
        let own = lines.iter().filter(|line| line.starts_with(&start));
        assert_eq!(own.count(), 1, "{lines:?}");
    }
    assert_eq!(lines.len(), 3, "{lines:?}");
    let never = ("/never".to_owned(), Some("data-fails".to_owned()), 390);
    assert_eq!(told.no_error_view, [never]);
    Ok(())
}

#[test]
fn a_deep_page_is_measured_and_a_block_in_front_is_the_only_new_element() -> Fine {
    let deep = |text: &str| {
        let (open, close) = ("<div>".repeat(330), "</div>".repeat(330));
        html(&format!("{open}{text}{close}"))
    };
    let parts = "<header>h</header><main>m</main><footer>f</footer>";
    let front = format!("<div style='height:30px'>news</div>{parts}");
    let base = serve(BTreeMap::from([
        ("/deep", deep("a")),
        ("/front", html(parts)),
    ]))?;
    let head = serve(BTreeMap::from([
        ("/deep", deep("b")),
        ("/front", html(&front)),
    ]))?;
    let plan = plan(&base, &head, &["--route", "/deep", "--route", "/front"])?;
    let told = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(told.changed.len(), 2, "{:?}", told.changed);
    let what = told.what_moved(&("/front".to_owned(), None, 390));
    let new: Vec<&String> = what
        .iter()
        .filter(|line| line.ends_with("is new"))
        .collect();
    assert_eq!(new, ["body > div:nth-child(2) is new"], "{what:?}");
    assert!(
        !what.iter().any(|line| line.ends_with("is gone")),
        "{what:?}"
    );
    Ok(())
}

/// #1046, #1533 and #1438: the answer names what moved, old faults on request, and a page whose data fails in both apps.
#[test]
fn the_answer_names_what_moved_the_old_faults_and_a_page_that_can_be_an_error_view() -> Fine {
    let data = TempFolder::create("screen-moved")?;
    let name = "tools/agent-browser";
    copy_tree(
        &data_home()?.join(name),
        &data.path().join("hard-eng").join(name),
    )?;
    let page = |height: u32| {
        html(&format!(
            "<p style='height:{height}px;margin:0'>a</p><p class=wide>b</p><script>fetch('/none').then(()=>{{}})</script>"
        ))
    };
    let base = serve(BTreeMap::from([("/a", page(20))]))?;
    let head = serve(BTreeMap::from([("/a", page(50))]))?;
    let told = |more: &[&str]| -> Result<_, Box<dyn std::error::Error>> {
        let out = program()?
            .env("XDG_DATA_HOME", data.path())
            .args(["screen", "--base", &base, "--head", &head, "--width", "390"])
            .args(["--route", "/a"])
            .args(more)
            .args(browser()?)
            .output()?;
        Ok(String::from_utf8([out.stdout, out.stderr].concat())?)
    };
    let text = told(&["--old"])?;
    for part in [
        "body > p:nth-child(2) is 390 x 50 px, before 390 x 20",
        "body > p:nth-child(3) moved by 0,30 px",
        "not proved: /a at 390 px: a request for data fails in both apps",
        "old: /a at 390 px, page: ",
        "px too wide",
    ] {
        assert!(text.contains(part), "no {part:?} in\n{text}");
    }
    // The failed request is said once.
    assert_eq!(
        text.matches("a request for data fails").count(),
        1,
        "{text}"
    );
    assert!(!text.contains("a data request failed"), "{text}");
    let text = told(&["--see", "p"])?;
    assert!(
        !text.contains("not proved") && !text.lines().any(|line| line.starts_with("old: ")),
        "{text}"
    );
    Ok(())
}
