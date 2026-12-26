//! What a state waits for before it is taken, in a real browser: loads, loops, moving pages and frames.
mod browser_file;
mod screen_app;
mod screen_press;
mod screen_time;

use hard_eng::screen_run::{Plan, run};
use screen_app::{Reply, serve, tool};
use screen_press::{STEP, pressed};
use screen_time::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const SEE_OUT: &[&str] = &["--click", "#go", "--see", "#out:not(:empty)"];

/// Each page is sound, and its state needs what the page still has to do when the step or the `--see` comes.
#[test]
fn a_state_waits_for_the_answer_that_comes_after_a_loop_was_ended() -> Fine {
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
    let pages = vec![("/cancelled", cancelled), ("/polled", polled)];
    assert_lines(pages, &[("/cancelled", SEE_OUT), ("/polled", SEE_OUT)], &[])
}

#[test]
fn a_state_waits_for_what_the_page_still_has_to_do() -> Fine {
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
    let states: [(&'static str, String, &[&str]); 3] = [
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

/// On a busy machine the scripts of a page work for longer than its requests pause, and what they draw or ask for comes after that.
#[test]
fn a_page_whose_scripts_still_work_is_not_taken_as_finished() -> Fine {
    let part = "<p style='font-size:8px'>Three beds are open.</p>";
    let quick = page(&format!("<main id=m><h1>Beds</h1>{part}</main>"));
    let busy = |end: &str| {
        page(&format!(
            "<main id=m><h1>Beds</h1></main><script>const {{ port1, port2 }} = new MessageChannel(); let left = 40; port1.onmessage = () => {{ const end = performance.now() + 40; while (performance.now() < end); left -= 1; if (left > 0) port2.postMessage(0); else {{ {end} }} }}; port2.postMessage(0);</script>"
        ))
    };
    let draw = format!("m.insertAdjacentHTML('beforeend', \"{part}\")");
    let drawn = busy(&draw);
    let asked = busy(&format!("fetch('/slow.json').then(() => {{ {draw} }})"));
    for base in [drawn, asked] {
        let app = |body: String| {
            serve(move |path| match path {
                "/" => Reply::ok(&body),
                "/slow.json" => {
                    std::thread::sleep(std::time::Duration::from_millis(900));
                    Reply::ok("{}")
                }
                _ => Reply::none(),
            })
        };
        let (base, head) = (app(base)?, app(quick.clone())?);
        let program = screen_app::browser()?;
        let mut words = vec![
            "--base", &base, "--head", &head, "--route", "/", "--width", "390",
        ];
        words.extend(program.iter().map(String::as_str));
        let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
        let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
        assert_eq!(outcome.new_lines(), Vec::<String>::new());
    }
    Ok(())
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
        "/takes/" => Reply::ok(&body),
        "/takes/takes.js" => {
            let takes = count.fetch_add(1, Ordering::SeqCst);
            Reply::ok(&format!("const takes = {takes};"))
        }
        _ => Reply::none(),
    })?;
    let base = app(vec![("/takes/", page("<p style='padding:16px'>old</p>"))])?;
    let mut words = vec!["--base", &base, "--head", &head, "--width", "390"];
    let more = kept_data()?;
    words.extend(more.iter().map(String::as_str));
    words.extend(["--route", "/takes/", "--state", "used"]);
    words.extend(STEP);
    let plan = Plan::read(&words).map_err(|bad| format!("{bad:?}"))?;
    let outcome = run(&plan, &tool()?, None).map_err(|why| format!("{why:?}"))?;
    let lines = outcome.new_lines();
    assert!(lines.is_empty(), "{lines:?}");
    Ok(())
}
