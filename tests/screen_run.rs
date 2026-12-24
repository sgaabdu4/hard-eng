use hard_eng::screen_page::Unread;
use hard_eng::screen_run::{App, BadWord, NotMeasured, Plan, Stopped, Why, new_line, run};
use hard_eng::screen_state::BadState;
use hard_eng::screen_store::{Kept, Sources};
use hard_eng::store::Store;
use hard_eng::work::TempFolder;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

type Fine = Result<(), Box<dyn std::error::Error>>;

const BASE: &str = "http://127.0.0.1:4100";
const HEAD: &str = "http://localhost:4200/";

fn words(routes: &[&'static str], widths: &[&'static str]) -> Vec<&'static str> {
    let mut words = vec!["--base", BASE, "--head", HEAD];
    words.extend(routes.iter().flat_map(|route| ["--route", route]));
    words.extend(widths.iter().flat_map(|width| ["--width", width]));
    words
}

fn refused(words: &[&str]) -> Vec<BadWord> {
    Plan::read(words).err().unwrap_or_default()
}

/// A stand-in for the browser tool: it writes its words to `calls` and answers from the files of the opened page.
struct Tool {
    folder: TempFolder,
}

const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
[ "$1" = --executable-path ] && shift 2
session=$2; shift 5
echo "$session $*" >> "$here/calls"
ok='{"success":true,"data":{}}'
case "$1 $2" in
  "open about:blank") echo "$ok" ;;
  open\ *) echo "$2" | sed 's|.*:\([0-9]*\)/\(.*\)|\1-\2|' > "$here/$session.at"; echo "$ok" ;;
  set\ *) echo "$3" > "$here/width"; echo "$ok" ;;
  wait\ * | close*) echo "$ok" ;;
  click\ * | fill\ *)
    next="$(cat "$here/$session.at")~$(echo "$2" | tr -dc a-z)"
    if [ -e "$here/$next.eval" ]; then echo "$next" > "$here/$session.at"; echo "$ok"
    else echo '{"success":false,"data":null}'; fi ;;
  *)
    file="$here/$(cat "$here/$session.at").$1"
    case "$(cat)" in *'"still"'*) echo "$ok"; exit ;; esac
    sed "s/:390}/:$(cat "$here/width")}/" "$file"
    if [ -e "$file.next" ]; then mv "$file.next" "$file"; fi ;;
esac
"#;

impl Tool {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let folder = TempFolder::create("screen-tool")?;
        let tool = Self { folder };
        fs::write(tool.path(), STAND_IN)?;
        fs::set_permissions(tool.path(), fs::Permissions::from_mode(0o755))?;
        Ok(tool)
    }

    fn path(&self) -> PathBuf {
        self.folder.path().join("tool")
    }

    fn page(&self, name: &str, status: u16, overflow: &[(&str, u32)]) -> Fine {
        self.printed_page(name, status, overflow, "e")
    }

    fn state(&self, name: &str, look: &str, overflow: &[(&str, u32)]) -> Fine {
        self.looked_page(name, 200, overflow, "e", look)
    }

    fn printed_page(&self, name: &str, status: u16, overflow: &[(&str, u32)], print: &str) -> Fine {
        self.looked_page(name, status, overflow, print, "a")
    }

    fn looked_page(
        &self,
        name: &str,
        status: u16,
        overflow: &[(&str, u32)],
        print: &str,
        look: &str,
    ) -> Fine {
        let overflow: Vec<_> = overflow
            .iter()
            .map(|(element, pixels)| {
                serde_json::json!({"part": "footer", "element": element, "pixels": pixels})
            })
            .collect();
        let path = name.split_once('-').map_or("", |(_, path)| path);
        let path = path.split('~').next().unwrap_or_default();
        let page = serde_json::json!({
            "status": status, "path": format!("/{path}"), "width": 390, "isBlank": false, "look": look.repeat(64),
            "parts": {"footer": {"print": {"digest": print.repeat(64)}, "elements": ["a-1", "a-2"]}}, "places": [], "overflow": overflow,
        });
        for (call, data) in [
            (
                "a11y",
                serde_json::json!({"violations": [], "incomplete": []}),
            ),
            ("eval", serde_json::json!({"result": page.to_string()})),
            ("console", serde_json::json!({"messages": []})),
            ("errors", serde_json::json!({"errors": []})),
        ] {
            let answer = serde_json::json!({"success": true, "data": data});
            let file = self.folder.path().join(format!("{name}.{call}"));
            fs::write(file, answer.to_string())?;
        }
        Ok(())
    }

    fn calls(&self) -> Result<String, std::io::Error> {
        fs::read_to_string(self.folder.path().join("calls"))
    }
}

fn plan(routes: &[&'static str]) -> Result<Plan, String> {
    Plan::read(&words(routes, &["390"])).map_err(|bad| format!("{bad:?}"))
}

#[test]
fn a_good_command_is_read() {
    assert_eq!(refused(&words(&["/", "/a/b"], &["390", "1280"])), vec![]);
    let mut with_browser = words(&["/"], &["200"]);
    with_browser.extend(["--browser", "/opt/chrome"]);
    assert_eq!(refused(&with_browser), vec![]);
}

#[test]
fn each_bad_word_is_named() {
    assert_eq!(
        refused(&[]),
        vec![
            BadWord::Missing("--base"),
            BadWord::Missing("--head"),
            BadWord::Missing("--route"),
            BadWord::Missing("--width"),
        ]
    );
    assert_eq!(
        refused(&words(
            &["/", "a", "/a?b", "/"],
            &["390", "199", "4001", "x"]
        )),
        vec![
            BadWord::Twice("--route"),
            BadWord::Route(1),
            BadWord::Route(2),
            BadWord::Width(1),
            BadWord::Width(2),
            BadWord::Width(3),
        ]
    );
    let mut more = words(&["/"], &["390"]);
    more.extend(["loose", "--width"]);
    assert_eq!(
        refused(&more),
        vec![BadWord::Flag, BadWord::NoValue("--width")]
    );
}

#[test]
fn the_digests_of_the_two_apps_come_together_and_with_the_browser() {
    let [base, head] = ["1", "2"].map(|letter| letter.repeat(64));
    let read = |more: &[&str]| refused(&[&words(&["/"], &["390"])[..], more].concat());
    let both = ["--base-digest", &base, "--head-digest", &head];
    let browser = ["--browser", "/opt/chrome"];
    assert_eq!(read(&[&both[..], &browser].concat()), vec![]);
    assert_eq!(read(&both), vec![BadWord::Missing("--browser")]);
    for (one, other) in [(&both[..2], "--head-digest"), (&both[2..], "--base-digest")] {
        let words = [one, &browser].concat();
        assert_eq!(read(&words), vec![BadWord::Missing(other)]);
    }
    for (at, app) in [(1, App::Base), (3, App::Head)] {
        for bad in ["", "1", &"A".repeat(64)] {
            let mut words = [&both[..], &browser].concat();
            words[at] = bad;
            assert_eq!(read(&words), vec![BadWord::Digest(app)]);
        }
    }
}

#[test]
fn only_an_address_of_this_machine_is_opened() {
    for bad in [
        "https://example.invalid",
        "http://10.0.0.1:3000",
        "http://localhost.example.invalid:3000",
        "http://user@127.0.0.1:3000",
        "http://127.0.0.1:3000/path",
        "http://127.0.0.1:3000/?a=1",
        "file:///etc",
        "127.0.0.1:3000",
        "",
    ] {
        for (app, flag) in [(App::Base, 1), (App::Head, 3)] {
            let mut words = words(&["/"], &["390"]);
            words[flag] = bad;
            assert_eq!(refused(&words), vec![BadWord::Address(app)], "{bad}");
        }
    }
    let mut same = words(&["/"], &["390"]);
    same[3] = "http://localhost:4100";
    assert_eq!(refused(&same), vec![BadWord::SamePort]);
    same[3] = "http://[::1]:4300";
    assert_eq!(refused(&same), vec![]);
}

#[test]
fn a_new_fault_of_the_head_blocks_and_an_old_one_does_not() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[("a-1", 7)])?;
    tool.page("4200-a", 200, &[("a-1", 7)])?;
    let judged = run(&plan(&["/a"])?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    assert!(!judged.blocks());
    assert_eq!(judged.old_findings().len(), 1);
    tool.page("4200-a", 200, &[("a-1", 7), ("a-2", 3)])?;
    let judged = run(&plan(&["/a"])?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    let lines: Vec<String> = judged.new_findings().iter().map(new_line).collect();
    assert_eq!(
        lines,
        vec!["/a at 390 px, footer: a-2 is 3 px too wide; the base does not have this fault"]
    );
    Ok(())
}

#[test]
fn a_new_page_pays_for_a_shared_part_only_when_the_change_can_have_made_the_fault() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[("a-1", 7)])?;
    tool.page("4100-new", 404, &[])?;
    tool.page("4200-new", 200, &[("a-1", 7)])?;
    let causes = |routes: &[&'static str]| -> Result<Vec<String>, Box<dyn std::error::Error>> {
        let judged = run(&plan(routes)?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
        Ok(judged.new_findings().iter().map(new_line).collect())
    };
    tool.page("4200-a", 200, &[("a-1", 7)])?;
    assert_eq!(causes(&["/a", "/new"])?, Vec::<String>::new());
    tool.printed_page("4200-a", 200, &[("a-1", 7)], "f")?;
    assert_eq!(
        causes(&["/a", "/new"])?,
        vec![
            "/new at 390 px, footer: a-1 is 7 px too wide; other pages have it at the base, but this part is not the same in both apps, so the change can have made it"
        ]
    );
    assert_eq!(
        causes(&["/new"])?,
        vec!["/new at 390 px, footer: a-1 is 7 px too wide; no base page shows this element"]
    );
    Ok(())
}

#[test]
fn a_page_that_cannot_be_measured_is_never_a_pass() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 500, &[])?;
    tool.page("4200-a", 404, &[])?;
    tool.page("4100-b", 200, &[])?;
    tool.page("4200-b", 200, &[])?;
    fs::write(tool.folder.path().join("4200-b.a11y"), "not json")?;
    let missed = |app, route: &str, why| NotMeasured {
        app,
        route: route.into(),
        state: None,
        width: 390,
        why: Why::Unread(why),
    };
    assert_eq!(
        run(&plan(&["/a", "/b"])?, &tool.path(), None),
        Err(Stopped::NotMeasured(vec![
            missed(App::Base, "/a", Unread::PageStatus(500)),
            missed(App::Head, "/a", Unread::PageMissing),
            missed(App::Head, "/b", Unread::AnswerForm),
        ]))
    );
    Ok(())
}

#[test]
fn a_tool_that_does_not_start_is_never_a_pass() -> Fine {
    let missed = |app| NotMeasured {
        app,
        route: "/a".into(),
        state: None,
        width: 390,
        why: Why::NoStart,
    };
    let folder = TempFolder::create("screen-no-tool")?;
    assert_eq!(
        run(&plan(&["/a"])?, &folder.path().join("none"), None),
        Err(Stopped::NotMeasured(vec![
            missed(App::Base),
            missed(App::Head)
        ]))
    );
    Ok(())
}

#[test]
fn each_app_has_its_own_session_and_each_session_is_closed() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[])?;
    tool.page("4200-a", 500, &[])?;
    tool.page("4100-b", 200, &[])?;
    tool.page("4200-b", 200, &[])?;
    assert!(run(&plan(&["/a", "/b"])?, &tool.path(), None).is_err());
    let calls = tool.calls()?;
    for (app, port) in [("base", "127.0.0.1:4100"), ("head", "localhost:4200")] {
        let session = format!("hard-eng-{}-{app} ", std::process::id());
        let own: Vec<&str> = calls
            .lines()
            .filter_map(|line| line.strip_prefix(&session))
            .collect();
        assert!(own.contains(&format!("open http://{port}/a").as_str()));
        let around: Vec<&str> = own
            .iter()
            .copied()
            .filter(|call| *call == "close" || call.starts_with("open http"))
            .collect();
        assert_eq!(around.len(), 5);
        assert!(around.iter().step_by(2).all(|call| *call == "close"));
    }
    Ok(())
}

const OPEN: [&str; 4] = ["--state", "open", "--click", "menu"];

fn plan_of(words: &[&str]) -> Result<Plan, String> {
    Plan::read(words).map_err(|bad| format!("{bad:?}"))
}

#[test]
fn each_bad_state_is_named() {
    let read = |more: &[&'static str]| refused(&[&words(&["/a"], &["390"])[..], more].concat());
    let state = |bad| vec![BadWord::State(bad)];
    let good = [
        &OPEN[..],
        &[
            "--fill", "#name", "Ann B", "--press", "Enter", "--hover", "#b",
        ],
        &["--state", "shut", "--press", "Escape"],
        &["--route", "/b"],
        &OPEN,
    ];
    assert_eq!(read(&good.concat()), vec![]);
    assert_eq!(read(&["--click", "a"]), state(BadState::StepWithNoState));
    let late = [&OPEN[..], &["--route", "/b", "--click", "a"]].concat();
    assert_eq!(read(&late), state(BadState::StepWithNoState));
    assert_eq!(read(&["--state", "open"]), state(BadState::NoStep(0)));
    assert_eq!(read(&[OPEN, OPEN].concat()), state(BadState::Twice(1)));
    assert_eq!(
        read(&["--state", "a b", "--click", "a"]),
        state(BadState::Name(0))
    );
    for step in [["--click", "--all"], ["--press", ""], ["--hover", "a\nb"]] {
        let words = [&["--state", "open"][..], &step].concat();
        assert_eq!(read(&words), state(BadState::Step(0)));
    }
    let first = [&OPEN[..], &words(&["/a"], &["390"])].concat();
    assert_eq!(refused(&first), state(BadState::NoRoute(0)));
    for flag in ["--state", "--click", "--fill"] {
        assert_eq!(read(&[flag]), vec![BadWord::NoValue(flag)]);
    }
}

#[test]
fn a_state_is_measured_and_a_state_of_the_head_alone_is_compared_with_the_plain_page() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[("a-1", 7)])?;
    tool.page("4200-a", 200, &[("a-1", 7)])?;
    tool.state("4200-a~menu", "b", &[("a-1", 7), ("a-2", 3)])?;
    let lines = || -> Result<(Vec<String>, usize), Box<dyn std::error::Error>> {
        let plan = plan_of(&[&words(&["/a"], &["390"])[..], &OPEN].concat())?;
        let judged = run(&plan, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
        let new = judged.new_findings().iter().map(new_line).collect();
        Ok((new, judged.old_findings().len()))
    };
    let new = "/a in state open at 390 px, footer: a-2 is 3 px too wide; the base does not have this fault";
    assert_eq!(lines()?, (vec![new.to_owned()], 2));
    tool.state("4100-a~menu", "b", &[("a-1", 7), ("a-2", 3)])?;
    assert_eq!(lines()?, (vec![], 3));
    Ok(())
}

#[test]
fn a_state_that_the_head_does_not_reach_is_never_a_pass() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[])?;
    tool.page("4200-a", 200, &[])?;
    let plan = plan_of(&[&words(&["/a"], &["390"])[..], &OPEN].concat())?;
    let missed = |why| {
        Err(Stopped::NotMeasured(vec![NotMeasured {
            app: App::Head,
            route: "/a".into(),
            state: Some("open".into()),
            width: 390,
            why,
        }]))
    };
    assert_eq!(run(&plan, &tool.path(), None), missed(Why::Step(1)));
    tool.state("4200-a~menu", "a", &[])?;
    assert_eq!(run(&plan, &tool.path(), None), missed(Why::SameAsPlain));
    Ok(())
}

fn sources(letters: [&str; 4]) -> Sources {
    let [base, head, tool, browser] = letters.map(|letter| letter.repeat(64));
    Sources {
        base,
        head,
        tool,
        browser,
    }
}

#[test]
fn a_capture_is_taken_again_when_anything_that_it_comes_from_is_different() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a", "4100-b", "4200-b"] {
        tool.page(name, 200, &[("a-1", 7)])?;
        for menu in ["menu", "list"] {
            tool.state(&format!("{name}~{menu}"), "b", &[("a-1", 7)])?;
        }
    }
    let store = Store::new(tool.folder.path().join("store"));
    let taken = |plan: &Plan, letters| -> Result<usize, Box<dyn std::error::Error>> {
        let before = tool
            .calls()
            .map_or(0, |calls| calls.matches(" a11y").count());
        let kept = Kept::new(&store, sources(letters)).ok_or("a bad source")?;
        run(plan, &tool.path(), Some(&kept)).map_err(|why| format!("{why:?}"))?;
        let after = tool
            .calls()
            .map_or(0, |calls| calls.matches(" a11y").count());
        Ok(after - before)
    };
    let one = plan(&["/a"])?;
    let same = ["1", "2", "3", "4"];
    assert_eq!(taken(&one, same)?, 4);
    assert_eq!(taken(&one, same)?, 0);
    assert_eq!(taken(&one, ["5", "2", "3", "4"])?, 2);
    assert_eq!(taken(&one, ["1", "6", "3", "4"])?, 2);
    assert_eq!(taken(&one, ["1", "2", "5", "4"])?, 4);
    assert_eq!(taken(&one, ["1", "2", "3", "5"])?, 4);
    assert_eq!(taken(&one, ["1", "1", "3", "4"])?, 0);
    let both = plan(&["/a", "/b"])?;
    assert_eq!(taken(&both, same)?, 4);
    assert_eq!(taken(&both, same)?, 0);
    let wide = plan_of(&words(&["/a"], &["390", "1280"]))?;
    assert_eq!(taken(&wide, same)?, 4);
    assert_eq!(taken(&wide, same)?, 0);
    let state = |name, step| {
        plan_of(
            &[
                &words(&["/a"], &["390"])[..],
                &["--state", name, "--click", step],
            ]
            .concat(),
        )
    };
    assert_eq!(taken(&state("open", "menu")?, same)?, 4);
    assert_eq!(taken(&state("open", "menu")?, same)?, 0);
    assert_eq!(taken(&state("open", "list")?, same)?, 4);
    assert_eq!(taken(&state("wide", "list")?, same)?, 4);
    assert_eq!(taken(&state("open", "list")?, same)?, 0);
    assert_eq!(taken(&state("wide", "list")?, same)?, 0);
    Ok(())
}

#[test]
fn a_damaged_or_unstable_capture_is_never_used() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[])?;
    tool.page("4200-a", 200, &[])?;
    let folder = tool.folder.path().join("store");
    let store = Store::new(folder.clone());
    let kept = Kept::new(&store, sources(["1", "2", "3", "4"])).ok_or("a bad source")?;
    let one = plan(&["/a"])?;
    let page = fs::read_to_string(tool.folder.path().join("4200-a.eval"))?;
    let other = page.replace(&"a".repeat(64), &"c".repeat(64));
    assert_ne!(page, other);
    fs::write(tool.folder.path().join("4200-a.eval.next"), other)?;
    assert_eq!(
        run(&one, &tool.path(), Some(&kept)),
        Err(Stopped::NotMeasured(vec![NotMeasured {
            app: App::Head,
            route: "/a".into(),
            state: None,
            width: 390,
            why: Why::Unstable,
        }]))
    );
    let count = || tool.calls().map(|calls| calls.matches(" a11y").count());
    assert_eq!(count()?, 4);
    assert!(run(&one, &tool.path(), Some(&kept)).is_ok());
    assert_eq!(count()?, 6);
    for entry in fs::read_dir(&folder)? {
        for file in fs::read_dir(entry?.path())? {
            fs::write(file?.path(), "{}")?;
        }
    }
    assert!(run(&one, &tool.path(), Some(&kept)).is_ok());
    assert_eq!(count()?, 10);
    Ok(())
}

#[test]
fn a_source_that_is_not_a_digest_keeps_nothing() {
    let store = Store::new(PathBuf::from("none"));
    for bad in 0..4 {
        let mut letters = ["1", "2", "3", "4"];
        letters[bad] = "x";
        assert!(Kept::new(&store, sources(letters)).is_none());
    }
}
