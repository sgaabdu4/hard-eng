//! The accessibility rules of the browser tool's own audit, in a real browser: a new fault is a finding, an old one is not.
mod screen_app;

use hard_eng::screen_run::{Outcome, Plan, run};
use screen_app::{Reply, browser, serve, tool};

type Fine = Result<(), Box<dyn std::error::Error>>;
/// The route, the whole page of the base and the whole page of the head.
type Row = (&'static str, String, String);

fn document(lang: &str, head: &str, body: &str) -> String {
    format!(
        "<!doctype html><html{lang}><head><meta name=viewport content='width=device-width'><link rel=icon href='data:,'>{head}<style>
body {{ margin: 0; font: 16px/1.5 sans-serif; color: #111; background: #fff }} main {{ padding: 16px }} button, input, select {{ font: inherit; min-width: 44px; min-height: 44px }}
</style></head><body><main><h1>Orders</h1>{body}</main></body></html>"
    )
}

fn page(body: &str) -> String {
    document(" lang=en", "<title>Orders</title>", body)
}

fn compared(rows: &[Row]) -> Result<Outcome, Box<dyn std::error::Error>> {
    let app = |pages: Vec<(&'static str, String)>| {
        serve(move |path| {
            let found = pages.iter().find(|(route, _)| *route == path);
            found.map_or_else(Reply::none, |(_, body)| Reply::ok(body))
        })
    };
    let base = app(rows.iter().map(|row| (row.0, row.1.clone())).collect())?;
    let head = app(rows.iter().map(|row| (row.0, row.2.clone())).collect())?;
    let browser = browser()?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    words.extend(browser.iter().map(String::as_str));
    words.extend(rows.iter().flat_map(|row| ["--route", row.0]));
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    Ok(run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?)
}

const NO_NAME: &str = "<button><svg width=20 height=20 aria-hidden=true></svg></button>";
const IN_FRAME: &str = "<iframe title=pay width=300 height=80 srcdoc=\"<!doctype html><html lang=en><title>pay</title><main><button style='width:44px;height:44px'></button></main>\"></iframe>";
const IN_SHADOW: &str =
    "<div id=h></div><script>h.attachShadow({mode:'open'}).innerHTML='<button></button>'</script>";
const TABLE: &str = "<div style='overflow:auto'><table style='width:900px'><tr><td>one</td><td>two</td></tr></table></div>";
/// The rules that one page breaks together, and the body that breaks each.
const TOGETHER: [(&str, &str); 12] = [
    ("button-name", NO_NAME),
    (
        "link-name",
        "<a href=/a style='display:block;width:44px;height:44px'></a>",
    ),
    ("label", "<input type=email>"),
    ("select-name", "<select><option>one</option></select>"),
    (
        "image-alt",
        "<img width=40 height=40 src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E\">",
    ),
    (
        "aria-required-attr",
        "<div role=checkbox tabindex=0 aria-label=all style='width:44px;height:44px'></div>",
    ),
    (
        "aria-hidden-focus",
        "<div aria-hidden=true><button>Send</button></div>",
    ),
    ("list", "<ul><div>one</div></ul>"),
    (
        "nested-interactive",
        "<div role=button tabindex=0>Open <a href=/a>one</a></div>",
    ),
    (
        "svg-img-alt",
        "<svg role=img width=40 height=40><path d='M0 0h9v9z'/></svg>",
    ),
    ("scrollable-region-focusable", TABLE),
    (
        "meta-refresh",
        "<meta http-equiv=refresh content='900; url=/all'>",
    ),
];
/// A button with no name in a frame and in a shadow tree, each on its own page, so that neither hides the loss of another.
const ALONE: [(&str, &str, &str); 2] = [
    ("button-name", "/frame", IN_FRAME),
    ("button-name", "/shadow", IN_SHADOW),
];

#[test]
fn each_new_fault_of_the_accessibility_audit_is_a_finding_and_an_old_one_is_not() -> Fine {
    let mut rows: Vec<Row> = ALONE
        .iter()
        .map(|(_, route, body)| (*route, page("<p>old</p>"), page(body)))
        .collect();
    let together: String = TOGETHER.iter().map(|(_, body)| *body).collect();
    rows.push(("/all", page("<p>old</p>"), page(&together)));
    rows.push((
        "/lang",
        page("<p>a</p>"),
        document("", "<title>Orders</title>", "<p>a</p>"),
    ));
    rows.push((
        "/title",
        page("<p>a</p>"),
        document(" lang=en", "", "<p>a</p>"),
    ));
    let told = compared(&rows)?;
    let lines = told.new_lines();
    let page_rules = [
        ("html-has-lang", "/lang", ""),
        ("document-title", "/title", ""),
    ];
    let together = TOGETHER.map(|(rule, _)| (rule, "/all", ""));
    for (rule, route, _) in together.iter().chain(&ALONE).chain(&page_rules) {
        let start = format!("{route} at ");
        let own: Vec<&String> = lines
            .iter()
            .filter(|line| line.starts_with(&start))
            .collect();
        assert!(
            own.iter()
                .any(|line| line.contains(&format!("the accessibility rule {rule}"))),
            "{route}: {own:?} of {lines:?}"
        );
    }

    let old: Vec<Row> = rows
        .iter()
        .map(|(route, _, bad)| {
            let changed = bad.replace("<h1>Orders</h1>", "<h1>Orders</h1><p>one more line</p>");
            (*route, bad.clone(), changed)
        })
        .collect();
    let told = compared(&old)?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    assert!(told.judged.old_findings().len() >= TOGETHER.len() + ALONE.len());
    Ok(())
}

#[test]
fn what_no_person_can_reach_or_the_project_does_not_own_is_no_finding() -> Fine {
    let foreign = serve(|_| {
        Reply::ok("<!doctype html><html lang=en><title>map</title><main><button></button></main>")
    })?;
    let bodies = [
        (
            "/behind",
            format!(
                "{NO_NAME}<dialog id=d aria-label=ask><p>Delete it?</p><button>Yes</button></dialog><script>d.showModal()</script>"
            ),
        ),
        (
            "/behind-role",
            format!(
                "{NO_NAME}<div role=dialog aria-modal=true aria-label=ask style='position:fixed;inset:0;background:#fff'><button>Yes</button></div>"
            ),
        ),
        (
            "/menu",
            "<div aria-hidden=true><button>Open</button></div><div role=menu aria-label=more><div role=menuitem tabindex=-1 id=i>Copy</div></div><script>i.focus()</script>".into(),
        ),
        // tests/lint_rules.rs holds that the lint accepts the same box.
        (
            "/region",
            format!(
                "{}<div inert>{NO_NAME}</div><iframe title=map width=300 height=80 src='{foreign}/map'></iframe>",
                TABLE.replace("<div", "<div role=region aria-label=Sums tabindex=0")
            ),
        ),
    ];
    let rows: Vec<Row> = bodies
        .into_iter()
        .map(|(route, body)| (route, page("<p>old</p>"), page(&body)))
        .collect();
    let lines = compared(&rows)?.new_lines();
    let named: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("accessibility rule"))
        .collect();
    assert_eq!(named, Vec::<&String>::new());
    Ok(())
}

#[test]
fn an_eleventh_old_fault_in_one_frame_or_shadow_tree_does_not_stop_the_measure() -> Fine {
    let many = |more: &str| {
        let buttons = "<button style=width:44px;height:44px></button>".repeat(12);
        page(&format!(
            "<div id=h></div><script>h.attachShadow({{mode:'open'}}).innerHTML='{buttons}'</script>{more}"
        ))
    };
    let told = compared(&[("/", many(""), many("<p>more</p>"))])?;
    assert_eq!(told.new_lines(), Vec::<String>::new());
    assert_eq!(told.measured, 2);
    Ok(())
}
