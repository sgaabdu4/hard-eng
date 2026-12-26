//! What one step on a page does, in a real browser. For each measure a planted page that fails and near-miss pages that pass.
mod browser_file;
mod screen_app;
mod screen_press;
mod screen_time;

use hard_eng::screen_run::{Plan, run};
use screen_app::{Reply, browser, serve, tool};
use screen_press::{STEP, pressed};
use screen_time::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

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
fn a_slow_tap_is_new() -> Fine {
    let slow = pressed(
        "",
        "const end = performance.now() + 400; while (performance.now() < end) {} out.textContent = 'done';",
    );
    let quick = pressed("", "out.textContent = 'done';");
    // The press answers at once, and one task then holds the page.
    let later = pressed(
        "",
        "setTimeout(() => { const end = performance.now() + 400; while (performance.now() < end) {} out.textContent = 'done'; }, 20);",
    );
    // A page of many elements: the time that the measures take on it is not the time of the page.
    let large = pressed(&"<p>row</p>".repeat(3000), "out.textContent = 'done';");
    let pages = vec![
        ("/busy", slow),
        ("/quick", quick),
        ("/later", later),
        ("/large", large),
    ];
    let steps = [
        ("/busy", STEP),
        ("/quick", STEP),
        ("/later", STEP),
        ("/large", STEP),
    ];
    assert_lines(
        pages,
        &steps,
        &[
            ("/busy", "a tap takes more than 200 ms"),
            ("/later", "one task holds a frame for more than 200 ms"),
        ],
    )
}

#[test]
fn a_control_that_moves_when_pressed_is_new() -> Fine {
    let fold = "room.style.height = '80px'; go.setAttribute('aria-expanded', 'true');";
    let jumps = pressed("<div id=room></div>", fold)
        .replace("<button id=go>", "<button id=go aria-expanded=false>");
    // A button under a list moves down as the list grows, and that is what a person expects.
    let grows = pressed(
        "<ul id=list></ul>",
        "list.innerHTML = '<li>a row</li><li>a row</li>';",
    );
    // Page buttons under a list, and a button that shows the rest of the list above it.
    let pager = page(
        "<main><ul><li>Bed 1</li><li>Bed 2</li><li>Bed 3</li><li>Bed 4</li></ul><nav aria-label=pages><button id=go>2</button></nav></main><script>go.onclick = () => { document.querySelector('ul').innerHTML = '<li>Bed 5</li>'; }</script>",
    );
    let more = pressed(
        "<ul id=list><li>Bed 1</li></ul>",
        "go.setAttribute('aria-expanded', 'true'); list.insertAdjacentHTML('beforeend', '<li>a row</li><li>a row</li>');",
    )
    .replace("<button id=go>", "<button id=go aria-expanded=false>");
    let pages = vec![
        ("/jumps", jumps),
        ("/grows", grows),
        ("/pager", pager),
        ("/more", more),
    ];
    let steps = [
        ("/jumps", STEP),
        ("/grows", STEP),
        ("/pager", STEP),
        ("/more", STEP),
    ];
    assert_lines(pages, &steps, &[("/jumps", "moves away under the finger")])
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
