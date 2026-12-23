use hard_eng::screen_page::Unread;
use hard_eng::screen_run::{App, BadWord, NotMeasured, Plan, Stopped, Why, new_line, run};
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
  "console --clear" | "errors --clear" | set\ * | wait\ * | close*) echo "$ok" ;;
  *) cat > /dev/null; cat "$here/$(cat "$here/$session.at").$1" ;;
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

    fn printed_page(&self, name: &str, status: u16, overflow: &[(&str, u32)], print: &str) -> Fine {
        let overflow: Vec<_> = overflow
            .iter()
            .map(|(element, pixels)| {
                serde_json::json!({"part": "footer", "element": element, "pixels": pixels})
            })
            .collect();
        let path = name.split_once('-').map_or("", |(_, path)| path);
        let page = serde_json::json!({
            "status": status, "path": format!("/{path}"), "width": 390, "isBlank": false,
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
    let judged = run(&plan(&["/a"])?, &tool.path()).map_err(|why| format!("{why:?}"))?;
    assert!(!judged.blocks());
    assert_eq!(judged.old_findings().len(), 1);
    tool.page("4200-a", 200, &[("a-1", 7), ("a-2", 3)])?;
    let judged = run(&plan(&["/a"])?, &tool.path()).map_err(|why| format!("{why:?}"))?;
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
        let judged = run(&plan(routes)?, &tool.path()).map_err(|why| format!("{why:?}"))?;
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
        width: 390,
        why: Why::Unread(why),
    };
    assert_eq!(
        run(&plan(&["/a", "/b"])?, &tool.path()),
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
        width: 390,
        why: Why::NoStart,
    };
    let folder = TempFolder::create("screen-no-tool")?;
    assert_eq!(
        run(&plan(&["/a"])?, &folder.path().join("none")),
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
    assert!(run(&plan(&["/a"])?, &tool.path()).is_err());
    let calls = tool.calls()?;
    for (app, port) in [("base", "127.0.0.1:4100"), ("head", "localhost:4200")] {
        let session = format!("hard-eng-{}-{app} ", std::process::id());
        let own: Vec<&str> = calls
            .lines()
            .filter_map(|line| line.strip_prefix(&session))
            .collect();
        assert!(own.contains(&format!("open http://{port}/a").as_str()));
        assert_eq!(own.last(), Some(&"close"));
    }
    Ok(())
}
