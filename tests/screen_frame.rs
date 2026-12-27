//! A page that loses the header, navigation or footer of the site: the rule on its own, and the command in a real browser.
mod command;
mod copied;
mod scratch;

use command::bun_dir;
use copied::copy_tree;
use hard_eng::screen_frame::{Lost, Seen, lost, uncompared};
use hard_eng::screen_page::Shared;
use hard_eng::work::tool_command;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, OnceLock};

type Tested = Result<(), Box<dyn Error>>;

const ALL: [Shared; 3] = [Shared::Header, Shared::Nav, Shared::Footer];

fn seen(rows: &[(&str, Option<&str>, u32, &[Shared])]) -> Seen {
    let row = |(route, state, width, shared): &(&str, Option<&str>, u32, &[Shared])| {
        let place = ((*route).into(), state.map(String::from), *width);
        (place, shared.iter().copied().collect::<BTreeSet<_>>())
    };
    rows.iter().map(row).collect()
}

fn told(base: &Seen, head: &Seen) -> Vec<String> {
    let line = |one: &Lost| format!("{:?} {:?}", one.place, one.shared);
    lost(base, head).iter().map(line).collect()
}

#[test]
fn a_page_is_compared_with_itself_at_each_width_and_state() {
    let base = seen(&[
        ("/a", None, 390, &[Shared::Header]),
        ("/a", None, 1280, &ALL),
        ("/a", Some("open"), 1280, &ALL),
    ]);
    assert_eq!(told(&base, &base), Vec::<String>::new());
    let head = seen(&[
        ("/a", None, 390, &[Shared::Header]),
        ("/a", None, 1280, &[Shared::Header, Shared::Footer]),
        ("/a", Some("open"), 1280, &[Shared::Header, Shared::Nav]),
        // A state that the base does not have can hide the page behind a dialog.
        ("/a", Some("new"), 1280, &[]),
    ]);
    assert_eq!(
        told(&base, &head),
        [
            r#"("/a", None, 1280) Nav"#,
            r#"("/a", Some("open"), 1280) Footer"#
        ]
    );
}

#[test]
fn a_new_page_is_compared_only_with_two_pages_of_its_section_that_agree() {
    let new = |route| seen(&[(route, None, 390, &[Shared::Header])]);
    let framed: &[Shared] = &[Shared::Header, Shared::Footer];
    let base = seen(&[
        ("/", None, 390, framed),
        ("/about", None, 390, framed),
        ("/blog/", None, 390, framed),
        ("/blog/a", None, 390, framed),
        ("/docs/a", None, 390, framed),
        ("/shop/a", None, 390, framed),
        ("/shop/b", None, 390, &[Shared::Header]),
        ("/shop/c", None, 390, framed),
        ("/wide/a", None, 1280, framed),
        ("/wide/b", None, 390, framed),
        ("/state/a", None, 390, framed),
        ("/state/b", Some("open"), 390, framed),
    ]);
    // A query names no other section, also when it holds a slash.
    for route in [
        "/new",
        "/blog/b",
        "/blog/b/",
        "/blog/b?from=/shop/a",
        "/blog/b/?tab=1",
    ] {
        let line = format!("({route:?}, None, 390) Footer");
        assert_eq!(told(&base, &new(route)), [line], "{route}");
    }
    // One page beside it, pages that do not agree, another width, a state, an error page and an own section say nothing.
    for route in [
        "/docs/b", "/shop/d", "/wide/c", "/state/c", "/404", "/500", "/x/y",
    ] {
        assert_eq!(told(&base, &new(route)), Vec::<String>::new(), "{route}");
    }
    let named = |route| uncompared(&base, &new(route));
    assert_eq!(named("/docs/b"), ["/docs/b"]);
    // Two pages beside it show a footer and one does not, so nobody knows if the new one should.
    assert_eq!(named("/shop/d"), ["/shop/d"]);
    for route in ["/new", "/404"] {
        assert_eq!(named(route), Vec::<String>::new(), "{route}");
    }
    // A run that measured only new pages says so for a page that lacks a part.
    assert_eq!(uncompared(&Seen::new(), &new("/a")), ["/a"]);
    let whole = seen(&[("/a", None, 390, &ALL)]);
    assert_eq!(uncompared(&Seen::new(), &whole), Vec::<String>::new());
    // One bare page, such as a sign-in page, does not tell that the site has no parts. Two do.
    let mut bare = seen(&[("/a", None, 390, &[]), ("/a", None, 1280, &[])]);
    assert_eq!(uncompared(&bare, &new("/docs/b")), ["/docs/b"]);
    bare.extend(seen(&[
        ("/404", None, 390, &[]),
        ("/b", Some("open"), 390, &[]),
    ]));
    assert_eq!(uncompared(&bare, &new("/docs/b")), ["/docs/b"]);
    bare.extend(seen(&[("/b", None, 390, &[])]));
    assert_eq!(uncompared(&bare, &new("/docs/b")), Vec::<String>::new());
}

const HEADER: &str =
    "<header><a href=/x style='display:inline-block;padding:14px'>home</a></header>";
const NAV: &str = "<nav><a href=/y style='display:inline-block;padding:14px'>menu</a></nav>";
const FOOTER: &str = "<footer><p>terms</p></footer>";

fn framed(main: &str) -> String {
    format!("{HEADER}{NAV}<main>{main}</main>{FOOTER}")
}

type Pages = Vec<(&'static str, String)>;

/// An app of this test. It lives until the test ends.
fn serve(pages: Pages) -> Result<String, std::io::Error> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let origin = format!("http://{}", listener.local_addr()?);
    let pages: Arc<BTreeMap<_, _>> = Arc::new(pages.into_iter().collect());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let pages = Arc::clone(&pages);
            std::thread::spawn(move || answer(stream, &pages));
        }
    });
    Ok(origin)
}

fn answer(mut stream: TcpStream, pages: &BTreeMap<&str, String>) -> Result<(), std::io::Error> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    reader.read_line(&mut first)?;
    let mut line = String::new();
    while reader.read_line(&mut line)? > 2 {
        line.clear();
    }
    let path = first.split(' ').nth(1).unwrap_or_default();
    let (status, body) = match pages.get(path) {
        Some(body) => ("200 OK", body.as_str()),
        None => ("404 Not Found", "none"),
    };
    let page = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'><title>t</title><link rel=icon href='data:,'>{body}</html>"
    );
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    )
}

/// The program with one data folder for all tests, which holds the browser tool.
fn program() -> Result<Command, Box<dyn Error>> {
    static DATA: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let link = || -> Result<PathBuf, Box<dyn Error>> {
        let data = scratch::scratch("screen-frame-data")?;
        let tool = bun_dir()?.with_file_name("agent-browser");
        copy_tree(&tool, &data.join("hard-eng/tools/agent-browser"))?;
        Ok(data)
    };
    let data = DATA.get_or_init(|| link().map_err(|error| error.to_string()));
    let mut program = command::program()?;
    program.env("XDG_DATA_HOME", data.clone()?);
    Ok(program)
}

/// One project with one session of the agent.
struct Desk {
    root: PathBuf,
    /// The desks share the data folder, and an open question belongs to its session.
    session: String,
}

impl Desk {
    fn new(name: &str) -> Result<Desk, Box<dyn Error>> {
        let root = scratch::scratch(&format!("frame-{name}"))?;
        let session = name.to_owned();
        let desk = Desk { root, session };
        desk.git(&["init", "-q", "-b", "feat/pages"])?;
        Ok(desk)
    }

    fn git(&self, args: &[&str]) -> Tested {
        let out = tool_command(Path::new("git"), &self.root)
            .args(args)
            .output()?;
        assert!(out.status.success(), "{out:?}");
        Ok(())
    }

    fn fed(&self, mut command: Command, input: &str) -> Result<Output, Box<dyn Error>> {
        let mut child = command
            .current_dir(&self.root)
            .env("CLAUDE_CODE_SESSION_ID", &self.session)
            .env_remove("CODEX_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.as_bytes()).ok();
        drop(stdin);
        Ok(child.wait_with_output()?)
    }

    /// The exit and the whole answer of the screen check.
    fn check(
        &self,
        apps: (&str, &str),
        routes: &[&str],
    ) -> Result<(Option<i32>, String), Box<dyn Error>> {
        let mut program = program()?;
        program.args([
            "screen", "--base", apps.0, "--head", apps.1, "--width", "390",
        ]);
        program.args(routes.iter().flat_map(|route| ["--route", route]));
        if let Some(file) = std::env::var_os("HARD_ENG_TEST_BROWSER") {
            program.arg("--browser").arg(file);
        }
        let out = self.fed(program, "")?;
        let text = String::from_utf8(out.stdout)? + &String::from_utf8(out.stderr)?;
        Ok((out.status.code(), text))
    }

    /// Runs the printed `hard-eng ask` as it stands and answers as the person does.
    fn follow(&self, told: &str, answer: &str) -> Tested {
        let (_, step) = told
            .split_once("hard-eng ask <<'ASK'\n")
            .ok_or("no command")?;
        let (record, _) = step.split_once("\nASK\n").ok_or("no end")?;
        let step = format!("hard-eng ask <<'ASK'\n{record}\nASK\n");
        let own = program()?;
        let folder = Path::new(own.get_program()).parent().ok_or("no folder")?;
        let path = std::env::join_paths(std::iter::once(folder.to_owned()).chain(
            std::env::split_paths(&std::env::var_os("PATH").ok_or("no PATH")?),
        ))?;
        let mut shell = Command::new("sh");
        shell.args(["-c", &step]).env("PATH", path);
        for (name, value) in own.get_envs() {
            if let Some(value) = value {
                shell.env(name, value);
            }
        }
        let asked = self.fed(shell, "")?;
        assert!(asked.status.success(), "{asked:?}");
        self.answers(answer)
    }

    /// The person writes a message.
    fn answers(&self, answer: &str) -> Tested {
        let event = json!({
            "session_id": self.session, "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
            "transcript_path": self.root.join("none.jsonl"), "cwd": self.root,
            "permission_mode": "default", "hook_event_name": "UserPromptSubmit", "prompt": answer,
        });
        let mut hook = program()?;
        hook.arg("hook");
        let out = self.fed(hook, &event.to_string())?;
        let said = String::from_utf8(out.stdout)?;
        assert!(
            said.contains("stored the answer"),
            "{said} {:?}",
            out.stderr
        );
        Ok(())
    }
}

#[test]
fn a_change_inside_a_shared_part_and_a_gain_of_one_are_no_finding() -> Tested {
    let base = serve(vec![
        ("/old", framed("a")),
        ("/gain", "<main>d</main>".into()),
        // The header of an article is content of its page.
        (
            "/card",
            "<article><header>title</header>text</article>".into(),
        ),
    ])?;
    let head = serve(vec![
        (
            "/old",
            framed("a").replace("menu", "more").replace("home", "start"),
        ),
        ("/gain", framed("d")),
        ("/card", "<p>text</p>".into()),
    ])?;
    let desk = Desk::new("same")?;
    let (code, told) = desk.check((&base, &head), &["/old", "/gain", "/card"])?;
    assert_eq!(code, Some(0), "{told}");
    Ok(())
}

#[test]
fn a_lost_part_blocks_until_it_is_back_or_the_person_says_yes() -> Tested {
    let base = serve(vec![("/lost", framed("b")), ("/more", framed("c"))])?;
    let hidden = FOOTER.replace("<footer", "<footer style='display:none'");
    let head = serve(vec![
        ("/lost", format!("{HEADER}{NAV}<main>b</main>{hidden}")),
        (
            "/more",
            format!("{HEADER}{NAV}<main>c</main><footer></footer>"),
        ),
        ("/new", format!("{HEADER}<main>e</main>{FOOTER}")),
    ])?;
    let desk = Desk::new("yes")?;
    let apps = (base.as_str(), head.as_str());
    let (code, told) = desk.check(apps, &["/lost"])?;
    assert_eq!(code, Some(1), "{told}");
    assert!(
        told.contains("new: /lost at 390 px: the footer is gone"),
        "{told}"
    );
    desk.follow(&told, "yes")?;

    // The yes covers what it names and nothing more, and a new page is compared with the pages beside it.
    let routes = ["/lost", "/more", "/new"];
    let (code, told) = desk.check(apps, &routes)?;
    assert_eq!(code, Some(1), "{told}");
    assert!(told.contains("the person said yes"), "{told}");
    assert!(
        told.contains("new: /more at 390 px: the footer is gone"),
        "{told}"
    );
    assert!(
        told.contains("new: /new at 390 px: this new page has no navigation"),
        "{told}"
    );
    assert!(!told.contains("new: /lost"), "{told}");
    desk.follow(&told, "no")?;
    let (code, told) = desk.check(apps, &routes)?;
    assert_eq!(code, Some(1), "{told}");
    assert!(told.contains("the person said no"), "{told}");
    assert!(!told.contains("hard-eng ask <<"), "{told}");
    // A no is changed by the words that the answer prints.
    let (_, back) = told.split_once("writes `").ok_or("no way back")?;
    let (back, _) = back.split_once('`').ok_or("no way back")?;
    desk.answers(back)?;
    let (code, told) = desk.check(apps, &routes)?;
    assert_eq!(code, Some(0), "{told}");
    Ok(())
}

#[test]
fn a_part_that_nobody_can_see_is_gone_and_one_that_was_never_seen_is_not() -> Tested {
    let whole = |main: &str, footer: &str| format!("{HEADER}{NAV}<main>{main}</main>{footer}");
    let styled = |part: &str, tag: &str, style: &str| {
        part.replace(&format!("<{tag}"), &format!("<{tag} style='{style}'"))
    };
    let unseen = [
        (
            "/one",
            [
                "height:0;overflow:hidden",
                "max-height:0;overflow:hidden",
                "position:absolute;left:-9999px",
            ],
        ),
        (
            "/two",
            [
                "position:fixed;top:0;transform:translateY(-100%)",
                "position:fixed;top:0;transform:translateY(200vh)",
                "clip-path:inset(100%)",
            ],
        ),
        (
            "/three",
            [
                "clip-path:circle(0)",
                "filter:opacity(0)",
                "position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)",
            ],
        ),
    ];
    let in_scroller = |foot: &str| {
        format!(
            "<div style='height:100vh;overflow:hidden'><div style='height:100%;overflow:auto'>{HEADER}{NAV}<main style='height:3000px'>a</main>{foot}</div></div>"
        )
    };
    let seen = [
        ("/scroller", in_scroller(FOOTER)),
        ("/below", whole("<p style='height:3000px'>a</p>", FOOTER)),
        (
            "/fixed",
            whole("a", &styled(FOOTER, "footer", "position:fixed;bottom:0")),
        ),
        (
            "/inset",
            whole(
                "a",
                &styled(FOOTER, "footer", "clip-path:inset(10%);overflow:hidden"),
            ),
        ),
        (
            "/slot",
            format!(
                "{HEADER}{NAV}<main>a</main><x-foot><template shadowrootmode=open><footer><slot></slot></footer></template><p>terms</p></x-foot>"
            ),
        ),
        (
            "/role",
            format!(
                "{HEADER}{NAV}<main>a</main><section><div role=contentinfo><p>terms</p></div></section>"
            ),
        ),
    ];
    // A closed menu at the base is no menu that the head can lose.
    let closed = "<nav style='position:fixed;left:0;top:0;transform:translateX(-100%)'><a href=/m>m</a></nav>";
    let mut base: Pages = vec![("/menu", format!("{HEADER}{closed}<main>a</main>{FOOTER}"))];
    let mut head: Pages = vec![("/menu", format!("{HEADER}<main>a</main>{FOOTER}"))];
    for (route, [header, nav, footer]) in unseen {
        let long = "<p style='height:5000px'>a</p>";
        base.push((route, whole(long, FOOTER)));
        let header = styled(HEADER, "header", header);
        let nav = styled(NAV, "nav", nav);
        let footer = styled(FOOTER, "footer", footer);
        head.push((route, format!("{header}{nav}<main>{long}</main>{footer}")));
    }
    for (route, page) in seen {
        base.push((route, whole("a", FOOTER)));
        head.push((route, page));
    }
    base.push(("/inside", whole("a", FOOTER)));
    head.push(("/inside", format!("{HEADER}{NAV}<main>a{FOOTER}</main>")));
    let routes: Vec<&str> = base.iter().map(|(route, _)| *route).collect();
    let desk = Desk::new("unseen")?;
    let (code, told) = desk.check((&serve(base)?, &serve(head)?), &routes)?;
    assert_eq!(code, Some(1), "{told}");
    let lost: BTreeSet<(&str, &str)> = told
        .lines()
        .filter_map(|line| line.strip_prefix("new: ")?.split_once(" at 390 px: the "))
        .filter_map(|(route, what)| Some((route, what.split_once(" is gone")?.0)))
        .collect();
    let parts = ["header", "navigation", "footer"];
    let mut wanted: BTreeSet<(&str, &str)> = unseen
        .into_iter()
        .flat_map(|(route, _)| parts.map(|part| (route, part)))
        .collect();
    wanted.insert(("/inside", "footer"));
    assert_eq!(lost, wanted, "{told}");
    assert!(told.contains("inside <main>"), "{told}");
    Ok(())
}

/// A person can scroll a box inside the page as well as the page, also when that box is the body.
#[test]
fn a_part_is_looked_for_in_each_box_that_a_person_can_scroll() -> Tested {
    let long = |footer: &str| format!("{HEADER}{NAV}<main style='height:3000px'>a</main>{footer}");
    let whole = long(FOOTER);
    let own = "<style>html,body{height:100%;margin:0;overflow-x:hidden}</style>";
    let inner = "<style>html{overflow:hidden}body{height:100vh;margin:0;overflow:auto}</style>";
    let shut = "<style>html,body{height:100%;margin:0;overflow:hidden}</style>";
    let down = "<style>#chat{height:90vh;overflow:auto}</style>";
    let start = "<script>document.querySelector('#chat').scrollTop = 9999</script>";
    let chat = format!("{down}<div id=chat>{whole}</div>{start}");
    let turned = format!(
        "{down}<div id=chat style='display:flex;flex-direction:column-reverse'><div>{whole}</div></div>"
    );
    let slotted = |style: &str| {
        format!(
            "{HEADER}{NAV}<x-foot><template shadowrootmode=open><footer style='{style}'><slot></slot></footer></template><p>terms</p></x-foot><main style='height:3000px'>a</main>"
        )
    };
    let rows = [
        (
            "/body",
            format!("{own}{whole}"),
            format!("{own}{}", long("")),
            true,
        ),
        (
            "/inner",
            format!("{inner}{whole}"),
            format!("{inner}{}", long("")),
            true,
        ),
        ("/style", whole.clone(), format!("{own}{whole}"), false),
        ("/shut", whole.clone(), format!("{shut}{whole}"), true),
        ("/chat", whole.clone(), chat.clone(), false),
        ("/turned", whole.clone(), turned, false),
        ("/top", chat.clone(), chat.replace(HEADER, ""), true),
        (
            "/slot",
            slotted(""),
            slotted("height:0;overflow:hidden"),
            true,
        ),
    ];
    let routes = rows.each_ref().map(|(route, ..)| *route);
    let wanted: BTreeSet<&str> = rows.iter().filter(|row| row.3).map(|row| row.0).collect();
    let base = serve(rows.iter().map(|row| (row.0, row.1.clone())).collect())?;
    let head = serve(rows.iter().map(|row| (row.0, row.2.clone())).collect())?;
    let (_, told) = Desk::new("boxes")?.check((&base, &head), &routes)?;
    let gone = told.lines().filter(|line| line.contains(" is gone"));
    let gone: BTreeSet<&str> = gone
        .filter_map(|line| line.strip_prefix("new: ")?.split(' ').next())
        .collect();
    assert_eq!(gone, wanted, "{told}");
    Ok(())
}

/// Two questions can name the same page. The answer that the person gave last counts.
#[test]
fn the_last_answer_on_a_page_counts_whatever_question_it_came_from() -> Tested {
    let base = serve(vec![("/a", framed("a")), ("/b", framed("b"))])?;
    let bare = |main: &str| format!("{HEADER}{NAV}<main>{main}</main>");
    let head = serve(vec![("/a", bare("a")), ("/b", bare("b"))])?;
    let desk = Desk::new("order")?;
    let apps = (base.as_str(), head.as_str());
    let mut first: Option<[String; 2]> = None;
    for (turn, last) in ["no", "yes", "no", "yes"].iter().enumerate() {
        let branch = format!("refs/heads/feat/{turn}");
        desk.git(&["symbolic-ref", "HEAD", &branch])?;
        // Turn 2 asks on a new branch after a yes, so the check must print a question there.
        let [one, both] = match &first {
            Some([one, both]) if turn != 2 => [one, both]
                .map(|told: &String| told.replace("branch feat/0", &format!("branch feat/{turn}"))),
            _ => [
                desk.check(apps, &["/a"])?.1,
                desk.check(apps, &["/a", "/b"])?.1,
            ],
        };
        desk.follow(&one, if *last == "no" { "yes" } else { "no" })?;
        desk.follow(&both, last)?;
        let (code, told) = desk.check(apps, &["/a"])?;
        assert_eq!(code, Some(i32::from(*last == "no")), "{turn}: {told}");
        first.get_or_insert([one, both]);
    }
    Ok(())
}

#[test]
fn a_question_in_other_words_with_the_same_act_gives_no_yes() -> Tested {
    let base = serve(vec![("/a", framed("a"))])?;
    let head = serve(vec![("/a", format!("{HEADER}{NAV}<main>a</main>"))])?;
    let desk = Desk::new("words")?;
    let apps = (base.as_str(), head.as_str());
    let (_, told) = desk.check(apps, &["/a"])?;
    let other = told.replace("The pages stay without these parts.", "Nothing changes.");
    assert_ne!(told, other);
    desk.follow(&other, "yes")?;
    let (code, told) = desk.check(apps, &["/a"])?;
    assert_eq!(code, Some(1), "{told}");
    Ok(())
}

#[test]
fn a_site_with_no_shared_part_gets_no_finding() -> Tested {
    let base = serve(vec![
        ("/a", "<div>menu</div><p>a</p>".into()),
        ("/b", "<p>b</p>".into()),
    ])?;
    let head = serve(vec![
        ("/a", "<p>a</p>".into()),
        ("/b", "<p>b</p>".into()),
        ("/c", "<p>c</p>".into()),
    ])?;
    let desk = Desk::new("bare")?;
    let (code, told) = desk.check((&base, &head), &["/a", "/b", "/c"])?;
    assert_eq!(code, Some(0), "{told}");
    assert!(!told.contains("navigation"), "{told}");
    fs::remove_dir_all(&desk.root)?;
    Ok(())
}
