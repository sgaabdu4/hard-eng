//! What one step on a page does, in a real browser. For each measure a planted page that fails and near-miss pages that pass.
mod browser_file;
mod screen_app;
mod screen_time;

use hard_eng::screen_run::{Plan, run};
use screen_app::{Reply, browser, serve, tool};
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

/// Each page is sound, and its state needs what the page still has to do when the step or the `--see` comes.
#[test]
fn a_state_waits_for_what_the_page_still_has_to_do() -> Fine {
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
    let see_out: &[&str] = &["--click", "#go", "--see", "#out:not(:empty)"];
    let states: [(&'static str, String, &[&str]); 5] = [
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
    ];
    let steps: Vec<(&'static str, &[&str])> = states.iter().map(|one| (one.0, one.2)).collect();
    let pages: Vec<(&'static str, String)> = states.into_iter().map(|one| (one.0, one.1)).collect();
    assert_lines(pages, &steps, &[])
}

#[test]
fn a_state_waits_for_a_loop_and_for_a_page_that_loads_itself_again() -> Fine {
    let ready = "m.innerHTML = '<p id=list>Three beds are open.</p>'";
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
    let states: [(&'static str, String, &[&str]); 4] = [
        ("/looped", looped, STEP),
        ("/ticked", ticked, STEP),
        ("/fetched", fetched, &["--click", "#go", "--see", "#list"]),
        ("/timed", timed, &["--click", "#go", "--see", "#list"]),
    ];
    let steps: Vec<(&'static str, &[&str])> = states.iter().map(|one| (one.0, one.2)).collect();
    let pages: Vec<(&'static str, String)> = states.into_iter().map(|one| (one.0, one.1)).collect();
    assert_lines(pages, &steps, &[])
}

#[test]
fn a_state_is_taken_on_a_page_that_moves_counts_or_has_a_frame() -> Fine {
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
    let states: [(&'static str, String, &[&str]); 6] = [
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
