//! A part of a page that stands in one place while the page opens and then jumps to another one.
mod screen_app;

use hard_eng::screen_run::{Outcome, Plan, run};
use screen_app::{Reply, browser, serve, tool};

type Fine = Result<(), Box<dyn std::error::Error>>;

const ROWS: &str = r#"["North bed has tomatoes", "South bed has beans", "East bed has kale"]"#;
const TREE: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='300' height='300'><rect width='300' height='300' fill='#263'/></svg>";
const TURN: &str = "row.classList.add('turned')";
const JUMPS: &str = "px while the page opens";

fn page(body: &str) -> String {
    format!(
        "<!doctype html><html lang=en><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'><title>t</title><style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} h1, p {{ margin: 0 0 8px }} main, footer {{ display: block; padding: 16px }} .bone {{ height: 20px; margin: 0 0 12px; background: #ddd }}
</style></head><body>{body}</body></html>"
    )
}

/// A heading and a row with a photo and a text. The class `turned` puts the photo on the right.
fn garden(size: u32, class: &str, script: &str) -> String {
    page(&format!(
        "<style>#row {{ display: flex; gap: 16px }} #row > div {{ flex: 1 }} .turned img {{ order: 2 }}</style><main><h1>Oak</h1><div id=row class='{class}'><img alt='An old oak' width={size} height={size} src='/tree.svg'><div><p>It has stood in the garden for years.</p></div></div></main>{script}"
    ))
}

/// The base shows the photo on the right, or the given page, from the start.
fn opened(
    base: &str,
    pages: Vec<(&'static str, String)>,
) -> Result<Outcome, Box<dyn std::error::Error>> {
    let routes: Vec<&'static str> = pages.iter().map(|one| one.0).collect();
    let base = base.to_owned();
    let start = move |pages: Option<Vec<(&'static str, String)>>| {
        let base = base.clone();
        serve(move |path| match path {
            "/tree.svg" => Reply::ok(TREE),
            "/late.css" => Reply::ok("#row img { order: 2 }"),
            "/plain.css" => Reply::ok("h1 { color: #222 }"),
            "/late.js" => Reply::ok(TURN),
            "/rows.json" => Reply::ok(ROWS),
            _ => pages.as_ref().map_or_else(
                || Reply::ok(&base),
                |pages| {
                    let found = pages.iter().find(|(route, _)| *route == path);
                    found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
                },
            ),
        })
    };
    let (base, head) = (start(None)?, start(Some(pages))?);
    let more = browser()?;
    let mut words = vec![
        "--base", &base, "--head", &head, "--width", "390", "--width", "1280",
    ];
    words.extend(more.iter().map(String::as_str));
    for route in &routes {
        words.extend(["--route", route]);
    }
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

fn after_load(work: &str) -> String {
    format!("<script>addEventListener('load', () => {{ {work} }})</script>")
}

#[test]
fn a_photo_that_jumps_while_the_page_opens_is_new() -> Fine {
    let frames = after_load(&format!(
        "requestAnimationFrame(() => requestAnimationFrame(() => {TURN}))"
    ));
    let style = after_load(
        "const link = document.createElement('link'); link.rel = 'stylesheet'; link.href = '/late.css'; document.head.append(link)",
    );
    let timer = format!("<script>setTimeout(() => {TURN}, 400)</script>");
    let deferred = "<script defer src='/late.js'></script>";
    let linked = format!("<link rel=stylesheet href='/plain.css'>{deferred}");
    let outcome = opened(
        &garden(300, "turned", ""),
        vec![
            ("/timer", garden(300, "", &timer)),
            ("/frames", garden(300, "", &frames)),
            ("/style", garden(300, "", &style)),
            ("/deferred", garden(300, "", deferred)),
            ("/small", garden(120, "", &timer)),
            ("/linked", garden(120, "", &linked)),
            ("/still", garden(300, "turned", "")),
        ],
    )?;
    let lines = outcome.new_lines();
    // One line stands for all widths, with the places at the width of the largest jump.
    for route in [
        "/timer",
        "/frames",
        "/style",
        "/deferred",
        "/small",
        "/linked",
    ] {
        let start = format!("{route} at 390, 1280 px");
        let own = |line: &&String| line.starts_with(&start) && line.contains(JUMPS);
        assert!(lines.iter().any(|line| own(&line)), "{start}: {lines:?}");
    }
    let small = lines
        .iter()
        .find(|line| line.starts_with("/small at ") && line.contains("img-"));
    let small = small.ok_or("the photo is not named")?;
    assert!(small.contains("jumps by 1128 px"), "{small}");
    assert!(small.contains("; at 1280 px from 16,"), "{small}");
    assert!(small.contains(" to 1144,"), "{small}");
    assert!(
        lines
            .iter()
            .all(|line| line.contains(JUMPS) && !line.starts_with("/still")),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn a_jump_that_the_base_has_too_is_old() -> Fine {
    let jumps = garden(
        300,
        "",
        &format!("<script>setTimeout(() => {TURN}, 400)</script>"),
    );
    let outcome = opened(&jumps, vec![("/", jumps.clone())])?;
    assert_eq!(outcome.new_lines(), Vec::<String>::new());
    Ok(())
}

#[test]
fn a_part_that_data_pushes_away_is_new_and_one_with_its_room_kept_is_not() -> Fine {
    let list = |room: &str| {
        page(&format!(
            "<main><h1>Plots</h1><div id=rows aria-busy=true{room}><div class=bone></div></div></main><footer><p>Open all year</p></footer><script type=module>fetch('/rows.json').then((reply) => reply.json()).then((data) => {{ rows.innerHTML = data.map((row) => `<p style='height:60px'>${{row}}</p>`).join(''); rows.removeAttribute('aria-busy') }}, () => {{ rows.innerHTML = '<p>The plots could not load.</p>'; rows.removeAttribute('aria-busy') }})</script>"
        ))
    };
    let outcome = opened(
        &page("<p>old</p>"),
        vec![
            ("/pushed", list("")),
            ("/kept", list(" style='min-height:204px'")),
        ],
    )?;
    let lines = outcome.new_lines();
    assert!(!lines.is_empty());
    assert!(
        lines
            .iter()
            .all(|line| line.starts_with("/pushed") && line.contains(JUMPS)),
        "{lines:?}"
    );
    Ok(())
}

#[test]
fn what_moves_nothing_else_or_was_never_seen_is_no_jump() -> Fine {
    // It slides in with a transform, which moves no other part.
    let slides = "<style>@keyframes come { from { transform: translateX(200px) } } main { animation: come 0.3s } @media (prefers-reduced-motion: reduce) { main { animation: none } }</style>";
    // Nobody sees the page before its script has set it up.
    let hidden = "<style>main { opacity: 0 } .ready { opacity: 1 }</style><script>setTimeout(() => { row.classList.add('turned'); document.querySelector('main').className = 'ready' }, 300)</script>";
    // The skeleton goes and the text comes in its place.
    let skeleton = page(
        "<main><h1>Oak</h1><div id=text><div style='height:72px;background:#ddd'></div></div><p>Open all year</p></main><script>setTimeout(() => { text.innerHTML = '<p style=\"height:72px;margin:0\">It has stood in the garden for years.</p>' }, 300)</script>",
    );
    let strip = page(
        "<style>#strip { display: flex; overflow: hidden } #strip > p { flex: 0 0 100%; margin: 0 }</style><main><h1>Oak</h1><div id=strip><p id=first>In the spring</p><p>In the autumn</p></div></main><style>#strip { width: 260px }</style><script>setTimeout(() => { first.style.marginLeft = '-100%' }, 300)</script>",
    );
    // The mark below the chosen tab lies on the line and moves nothing.
    let mark = page(
        "<main><h1>Oak</h1><div style='position:relative;height:60px'><p>Trees</p><i id=mark style='position:absolute;left:0;bottom:0;width:80px;height:20px;background:#263'></i></div></main><script>setTimeout(() => { mark.style.left = '200px' }, 300)</script>",
    );
    let outcome = opened(
        &page("<p>old</p>"),
        vec![
            ("/mark", mark),
            ("/slides", garden(120, "turned", slides)),
            ("/hidden", garden(120, "", hidden)),
            ("/skeleton", skeleton),
            ("/strip", strip),
        ],
    )?;
    let lines = outcome.new_lines();
    assert!(!lines.iter().any(|line| line.contains(JUMPS)), "{lines:?}");
    Ok(())
}

#[test]
fn an_old_late_control_hides_no_new_jump() -> Fine {
    let late = "<script type=module>fetch('/rows.json').then((reply) => reply.json()).then(() => { const more = document.createElement('button'); more.textContent = 'Remove'; more.style.cssText = 'height:44px;width:80px'; more.type = 'button'; line.prepend(more) }, () => { line.textContent = 'The plots could not load.' })</script>";
    let line = "<div id=line style='display:flex'><button type=button style='height:44px;width:80px'>Save</button></div>";
    let base = garden(300, "turned", &format!("{line}{late}"));
    let turn = format!("<script>setTimeout(() => {TURN}, 400)</script>");
    let head = garden(300, "", &format!("{line}{late}{turn}"));
    let lines = opened(&base, vec![("/", head)])?.new_lines();
    let own = |line: &&String| line.contains("img-") && line.contains("jumps by 948 px");
    assert_eq!(lines.iter().filter(own).count(), 1, "{lines:?}");
    Ok(())
}
