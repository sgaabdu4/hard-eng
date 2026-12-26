//! A switch in the header that keeps the address, in a real browser. For each measure a planted page that fails and near-miss pages that pass.
mod browser_file;
mod screen_app;
mod screen_time;

use screen_time::*;

const FEW: &str = "<p>two beds</p>";

const MANY: &str = "<div style='height:3000px'>seven beds</div>";

const PRESS: &[&str] = &["--click", "#second"];

/// A header with a word mark, a menu and a switch of two buttons. `click` runs when the second one is pressed.
fn switched(style: &str, content: &str, click: &str) -> String {
    page(&format!(
        "<style>header {{ display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: 16px }} header > * {{ white-space: nowrap }} header a {{ display: inline-block; padding: 12px }} [role=group] {{ justify-self: start }} {style}</style><header><b id=mark style='font-size:24px'>Garden</b><nav aria-label=top><a href='/beds'>Beds</a><a href='/tools'>Tools</a></nav><div role=group aria-label=season><button id=first aria-pressed=true>Spring</button> <button id=second aria-pressed=false>Autumn</button></div></header><main id=view>{content}</main><script>second.onclick = () => {{ first.setAttribute('aria-pressed', false); second.setAttribute('aria-pressed', true); view.insertAdjacentHTML('afterbegin', '<p>autumn</p>'); {click} }}</script>"
    ))
}

fn assert_pressed(
    width: &str,
    pages: Vec<(&'static str, String)>,
    planted: &[(&str, &str)],
) -> Fine {
    let steps: Vec<_> = pages.iter().map(|(route, _)| (*route, PRESS)).collect();
    assert_lines_at(width, pages, &steps, planted)
}

const LONGER_MARK: &str = "mark.textContent = 'Garden in late autumn';";

const ROW: &str = "header { display: flex }";

#[test]
fn a_header_switch_that_moves_sideways_when_pressed_is_new() -> Fine {
    let row = || switched(ROW, FEW, LONGER_MARK);
    let grid = switched("", FEW, LONGER_MARK);
    // The words of the switch change, and its right edge stays under the finger.
    let grows = switched(
        "[role=group] { justify-self: end }",
        FEW,
        "second.textContent = 'Autumn is on';",
    );
    // Another language has longer words, and the page says that it changed.
    let tongue = switched(
        ROW,
        FEW,
        "document.documentElement.lang = 'de'; mark.textContent = 'Garten im späten Herbst';",
    );
    // A strip of choices scrolls the chosen one into view.
    let strip = switched(
        "[role=group] { width: 120px; overflow-x: auto; justify-self: end } #second { margin-left: 60px }",
        FEW,
        "second.parentElement.scrollLeft = second.parentElement.scrollLeft ? 0 : 40;",
    );
    // A side menu that folds takes its own button with it.
    let side = page(&format!(
        "<nav aria-label=side style='position:fixed;left:0;top:0;bottom:0;width:300px;background:#eee'><button id=second aria-pressed=false style='position:absolute;right:0'>Pin</button></nav><main style='margin-left:300px'>{FEW}<p id=out></p></main><script>second.onclick = () => {{ second.setAttribute('aria-pressed', true); second.parentElement.style.width = '80px'; out.textContent = 'pinned'; }}</script>"
    ));
    assert_pressed(
        "640",
        vec![
            ("/row", row()),
            ("/grid", grid),
            ("/grows", grows),
            ("/tongue", tongue),
            ("/strip", strip),
            ("/side", side),
        ],
        &[
            ("/row", "moves away under the finger"),
            ("/grid", "moves away under the finger"),
        ],
    )?;
    assert_pressed(
        "1280",
        vec![("/row", row())],
        &[("/row", "moves away under the finger")],
    )
}

#[test]
fn a_header_switch_that_changes_the_width_of_the_page_is_new() -> Fine {
    let shorter = "view.innerHTML = '<p>two beds in autumn</p>';";
    let jumps = || switched("", MANY, shorter);
    let reserved = switched("html { scrollbar-gutter: stable }", MANY, shorter);
    // A filter in the content shortens its list, and a person asked for that.
    let filter = page(&format!(
        "<main><button id=second aria-pressed=false>Open only</button><div id=view>{MANY}</div></main><script>second.onclick = () => {{ second.setAttribute('aria-pressed', true); {shorter} }}</script>"
    ));
    let words = "the page changes its width";
    assert_pressed(
        "640",
        vec![
            ("/jumps", jumps()),
            ("/reserved", reserved),
            ("/filter", filter),
        ],
        &[("/jumps", words)],
    )?;
    // A phone draws its scroll bar over the page.
    let phone = switched("nav, #mark { display: none }", MANY, shorter);
    assert_lines(vec![("/phone", phone)], &[("/phone", PRESS)], &[])?;
    assert_pressed("1280", vec![("/jumps", jumps())], &[("/jumps", words)])
}

#[test]
fn a_header_that_changes_its_height_when_its_switch_is_pressed_is_new() -> Fine {
    let action = |hide: &str| {
        switched(
            "header { align-items: start }",
            FEW,
            &format!("tall.style.{hide};"),
        )
        .replace(
            "Garden</b>",
            "Garden <button id=tall style='height:80px'>Add</button></b>",
        )
    };
    let lower = action("display = 'none'");
    let kept = action("visibility = 'hidden'");
    // A switch that also opens a part of the header.
    let opens = switched(
        "header { align-items: start }",
        FEW,
        "mark.innerHTML = '<details open><summary>Garden</summary><p>All beds</p><p>All tools</p></details>';",
    );
    // A menu made of a box to tick, with no script and no mark that it opens something.
    let menu = page(&format!(
        "<style>header p {{ display: none }} #second:checked ~ p {{ display: block }}</style><header><label for=second style='display:inline-block;padding:12px'>Menu</label><input type=checkbox id=second style='width:44px;height:44px'><p>All beds</p><p>All tools</p></header><main>{FEW}</main>"
    ));
    // The same menu slides open: its words have a size before too, but nobody sees them.
    let slides = menu
        .replace(
            "<p>All beds</p><p>All tools</p>",
            "<div><p>All beds</p><p>All tools</p></div>",
        )
        .replace(
            "header p { display: none }",
            "header div { max-height: 0; overflow: hidden }",
        )
        .replace("~ p { display: block }", "~ div { max-height: 200px }");
    assert!(slides.contains("~ div { max-height"), "{slides}");
    let words = "changes its height by";
    assert_pressed(
        "640",
        vec![
            ("/lower", lower),
            ("/kept", kept),
            ("/opens", opens),
            ("/menu", menu.clone()),
            ("/slides", slides),
        ],
        &[("/lower", words)],
    )?;
    // The second press closes the menu.
    assert_lines(
        vec![("/menu", menu)],
        &[("/menu", &["--click", "#second", "--click", "#second"])],
        &[],
    )?;
    assert_pressed(
        "1280",
        vec![("/lower", action("display = 'none'"))],
        &[("/lower", words)],
    )
}

#[test]
fn a_strip_in_the_old_colour_below_a_short_page_is_new() -> Fine {
    let ground = "html { background: #f7f4ee } body { background: transparent }";
    let body = "document.body.style.background = '#faf0f3';";
    let strip = || switched(ground, FEW, body);
    let root = switched(
        ground,
        FEW,
        "document.documentElement.style.background = '#faf0f3';",
    );
    let filled = switched(&format!("{ground} body {{ min-height: 100vh }}"), FEW, body);
    // With no colour on the root element, the colour of the body fills the window.
    let spreads = switched("", FEW, body);
    let words = "keeps its old colour below its content";
    assert_pressed(
        "640",
        vec![
            ("/strip", strip()),
            ("/root", root),
            ("/filled", filled),
            ("/spreads", spreads),
        ],
        &[("/strip", words)],
    )?;
    assert_pressed("1280", vec![("/strip", strip())], &[("/strip", words)])
}

#[test]
fn a_header_switch_that_keeps_the_page_in_place_is_no_fault() -> Fine {
    let stable = || {
        switched(
            "html { scrollbar-gutter: stable; background: #f7f4ee } body { background: transparent } header { grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr) } #mark { overflow: hidden; text-overflow: ellipsis } [role=group] { position: relative } [role=group] i { position: absolute; left: 0; bottom: 0; width: 60px; height: 3px; background: #333; transition: transform .2s }",
            MANY,
            &format!("{LONGER_MARK} view.innerHTML = '<p>two beds in autumn</p>'; thumb.style.transform = 'translateX(70px)'; document.documentElement.style.background = '#faf0f3';"),
        )
        .replace("aria-label=season>", "aria-label=season><i id=thumb></i>")
    };
    for width in ["640", "1280"] {
        assert_pressed(width, vec![("/stable", stable())], &[])?;
    }
    Ok(())
}
