//! What a step does to the menus, lists and entrances of a page, in a real browser. For each measure a planted page that fails and near-miss pages that pass.
mod browser_file;
mod screen_app;
mod screen_pages;
mod screen_time;

use screen_pages::compared_at;
use screen_time::*;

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
        ("/notice", TWO),
        ("/under", TWO),
    ];
    assert_lines(
        vec![
            ("/shifts", shifts),
            ("/grows", grows),
            ("/drawer", drawer),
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
        ("/tab", TWO),
        ("/anchor", TWO),
        ("/part", back),
    ];
    assert_lines(
        vec![
            ("/keeps", keeps),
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
    // An app without addresses has buttons in its menu.
    let tabs = deaf
        .replace(
            "<a id=two href='#/two'>Two</a>",
            "<button id=two>Two</button>",
        )
        .replace("<a href='#/one'>One</a>", "<button>One</button>");
    // A button in a header of a page with no menu.
    let action = tabs
        .replace("<button>One</button>", "")
        .replace("<nav", "<header")
        .replace("</nav>", "</header>")
        .replace("'nav", "'header");
    assert!(!action.contains("<nav"), "{action}");
    let steps = [
        ("/deaf", TWO),
        ("/tabs", TWO),
        ("/action", TWO),
        ("/named", TWO),
        ("/brief", TWO),
        ("/plain", TWO),
    ];
    assert_lines(
        vec![
            ("/deaf", deaf),
            ("/tabs", tabs),
            ("/action", action),
            ("/named", named),
            ("/brief", brief),
            ("/plain", plain),
        ],
        &steps,
        &[
            ("/deaf", "takes no tap while the view changes"),
            ("/tabs", "takes no tap while the view changes"),
        ],
    )
}

/// An app of two views with buttons as its menu. `tap` runs on each tap, with `name` as the view that it asks for.
fn tabbed(style: &str, tap: &str) -> String {
    page(&format!(
        "<style>@keyframes in {{ from {{ opacity: .3 }} }} .in {{ animation: in .3s }} #app {{ min-height: 100vh }} main {{ min-height: 80vh }} {style}</style><div id=app><nav aria-label=top><button id=one aria-current=page>One</button><button id=two>Two</button></nav><main id=view></main></div><script>let open = ''; const rows = (name) => {{ let all = ''; for (let row = 0; row < 12; row += 1) all += `<p>${{name}} bed ${{row}}</p>`; return all; }}; const show = (name) => {{ open = name; view.innerHTML = rows(name); for (const one of [window.one, two]) {{ if (one.id === name) one.setAttribute('aria-current', 'page'); else one.removeAttribute('aria-current'); }} }}; show('one'); for (const tab of [window.one, two]) tab.onclick = () => {{ const name = tab.id; {tap} }};</script>"
    ))
}

const SHOW: &str = "if (name !== open) show(name);";

#[test]
fn a_page_that_fades_with_its_menu_is_new() -> Fine {
    let replay = |id: &str| {
        format!(
            "{SHOW} {id}.classList.remove('in'); void {id}.offsetWidth; {id}.classList.add('in');"
        )
    };
    let whole = tabbed("", &replay("app"));
    let part = tabbed("", &replay("view"));
    let slides = tabbed(
        "@keyframes in { from { translate: 0 8px } } @media (prefers-reduced-motion: reduce) { .in { animation: none } }",
        &replay("app"),
    );
    // The entrance of the first load keeps its last frame.
    let filled = tabbed("#app { animation: in .2s both }", SHOW);
    let dims = tabbed(
        "#app { transition: opacity .3s } #app.busy { opacity: .5 }",
        &format!(
            "{SHOW} app.classList.add('busy'); setTimeout(() => app.classList.remove('busy'), 150);"
        ),
    );
    // The old page still stands behind a sheet that repeats its menu.
    let sheet = tabbed(
        "#sheet { position: fixed; inset: 0; background: #fff }",
        "const all = app.innerHTML; app.insertAdjacentHTML('afterend', `<div id=sheet class=in>${all}</div>`);",
    );
    let steps = [
        ("/whole", TWO),
        ("/part", TWO),
        ("/slides", TWO),
        ("/filled", TWO),
        ("/dims", TWO),
        ("/sheet", TWO),
    ];
    assert_lines(
        vec![
            ("/whole", whole),
            ("/part", part),
            ("/slides", slides),
            ("/filled", filled),
            ("/dims", dims),
            ("/sheet", sheet),
        ],
        &steps,
        &[(
            "/whole",
            "fades with the menu in it after a step, for 300 ms",
        )],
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
    let gone = rows_page("list.firstElementChild.remove();");
    // Another filter shows other rows.
    let other = rows_page(
        "list.innerHTML = ''; setTimeout(() => { list.innerHTML = '<li>Pots</li><li>Trays</li><li>Sacks</li>'; }, 200);",
    );
    let steps = [("/blanks", TWO), ("/gone", TWO), ("/other", TWO)];
    assert_lines(
        vec![("/blanks", blanks), ("/gone", gone), ("/other", other)],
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
    let told = compared_at(
        "390",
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
    let busy =
        page("<main><button id=two>Go</button><p id=out></p></main><script src=/busy.js></script>");
    // A task of its own after the tap, as the scheduler of a framework starts one.
    let script = "const { port1, port2 } = new MessageChannel(); port1.onmessage = () => { const end = performance.now() + 400; while (performance.now() < end) {} out.textContent = 'done'; }; two.onclick = () => setTimeout(() => port2.postMessage(0), 20);";
    assert_lines(
        vec![("/busy", busy), ("/busy.js", script.to_owned())],
        &[("/busy", TWO)],
        &[("/busy", "; its script is /busy.js")],
    )
}
