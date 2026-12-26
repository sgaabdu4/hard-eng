//! A drag on a page, tried in a real browser.
mod browser_file;
mod screen_app;
mod screen_pages;
mod screen_time;

use screen_pages::compared_at;
use screen_time::*;

/// A list of nine rows. `lift` runs when a row is taken, and `drop` when it is let go over another one.
fn sortable(lift: &str, drop: &str) -> String {
    let rows: String = (1..=9)
        .map(|at| format!("<li id=r{at} style='height:80px;touch-action:none;user-select:none'>Photo {at}</li>"))
        .collect();
    page(&format!(
        "<main><div style='height:300px'>Photos</div><ul id=list style='margin:0;padding:0;list-style:none'>{rows}</ul><div style='height:900px'></div></main><script>
let held = null;
list.onpointerdown = (event) => {{ held = event.target.closest('li'); {lift} }};
onpointerup = (event) => {{ const over = document.elementFromPoint(event.clientX, event.clientY).closest('li'); if (held && over) {{ {drop} }} held = null; }};
</script>"
    ))
}

/// #1202
#[test]
fn a_page_that_jumps_when_a_drag_starts_is_new() -> Fine {
    let drop = "over.after(held);";
    let fine = sortable("", drop);
    let jump = sortable("scrollTo(0, 0);", drop);
    let step: &[&str] = &["--drag", "#r5", "#r6"];
    assert_lines(
        vec![("/fine", fine), ("/jump", jump)],
        &[("/fine", step), ("/jump", step)],
        &[("/jump", "a drag makes the page or its list jump by")],
    )
}

#[test]
fn a_drop_that_does_nothing_is_no_state() -> Fine {
    let step: &[&str] = &["--drag", "#r5", "#r7"];
    let told = compared_at("390", vec![("/dead", sortable("", ""))], &[("/dead", step)]);
    let why = told.err().ok_or("the dead drop passed")?.to_string();
    assert!(why.contains("SameAsPlain"), "{why}");
    Ok(())
}

/// A list that is sorted by the drag and drop of the browser itself.
#[test]
fn a_drop_of_the_browser_itself_is_a_state() -> Fine {
    let rows: String = (1..=5)
        .map(|at| format!("<li draggable=true id=r{at} style='height:80px'>Photo {at}</li>"))
        .collect();
    let native = page(&format!(
        "<main><ul id=list>{rows}</ul></main><script>
let held = null;
list.ondragstart = (event) => {{ held = event.target; }};
list.ondragover = (event) => event.preventDefault();
list.ondrop = (event) => {{ event.preventDefault(); event.target.closest('li').after(held); }};
</script>"
    ));
    let step: &[&str] = &["--drag", "#r1", "#r3"];
    assert_lines(vec![("/native", native)], &[("/native", step)], &[])
}
