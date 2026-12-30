use hard_eng::screen_browser::NoBrowser;
use hard_eng::screen_page::Unread;
use hard_eng::screen_run::{App, BadWord, NoSignIn, NotMeasured, Outcome, Plan, Stopped, Why, run};
use hard_eng::screen_state::BadState;
use hard_eng::screen_store::{Kept, Sources};
use hard_eng::store::Store;
use hard_eng::work::TempFolder;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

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
/// A click opens the page `<page>~<element>`. A click that the page does not hear opens `<page>+`, or stays.
struct Tool {
    folder: TempFolder,
}

const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
program=
[ "$1" = --executable-path ] && { program="[$2] "; shift 2; }
session=$2; shift 5
script=
if [ "$1" = eval ]; then
  case "$(cat)" in *'.ready()'*) script=ready ;; *'.ready(true)'*) script=step ;; *'.late()'*) script=late ;; *'password: document'*) script=visit ;; *requestIdleCallback*) script=idle ;; *'"moment"'*) script=flow ;; *'"still"'*) script=settle ;; *'kept.writes'*) script=saved ;; *'"blocked"'*) script=block ;; *) script=page ;; esac
fi
echo "$session $AGENT_BROWSER_SOCKET_DIR" >> "$here/sockets"
ls -ld "$AGENT_BROWSER_SOCKET_DIR" | cut -c1-10 >> "$here/modes"
[ -d "$AGENT_BROWSER_SOCKET_DIR" ] || exit 3
grep -q hard-eng "${AGENT_BROWSER_INIT_SCRIPTS%%,*}" || exit 3
# Without this word the tool writes a text beside the answer for a page that offers tools (#1481).
[ "$AGENT_BROWSER_NO_WEBMCP" = 1 ] || exit 3
echo "$session $program$* $script" | sed 's/ $//' >> "$here/calls"
ok='{"success":true,"data":{}}'
if [ -e "$here/fail" ] && echo "$* $script" | grep -q "$(cat "$here/fail")"; then
  echo '{"success":false,"data":null}'; exit
fi
if [ -e "$here/$session.lose" ] && echo "$* $script" | grep -q "$(head -1 "$here/$session.lose")"; then
  sed -i 1d "$here/$session.lose"; [ -s "$here/$session.lose" ] || rm "$here/$session.lose"
  echo '{"success":false,"data":null,"error":"os error 35 (the command reached the daemon but no response came back; it may or may not have run, so it was not retried)"}'; exit
fi
# A page can be another one at its second opening.
go() {
  echo "$1" > "$here/$session.at"
  if [ -e "$here/$1.seen" ] && [ -e "$here/$1.eval.next" ]; then
    mv "$here/$1.eval.next" "$here/$1.eval"
    [ -e "$here/$1.eval.next.next" ] && mv "$here/$1.eval.next.next" "$here/$1.eval.next"
  fi
  touch "$here/$1.seen"
}
if [ -e "$here/linger" ] && [ "$1" = console ]; then
  cat "$here/$(cat "$here/$session.at").$1"; exec >&-; exec sleep 30
fi
case "$1 $2" in
  "open about:blank") rm -f "$here/$session.dead"; echo "$ok" ;;
  open\ *) go "$(echo "$2" | sed 's|.*:\([0-9]*\)/\(.*\)|\1-\2|')"; echo "$ok" ;;
  "set media") echo "$ok" ;;
  set\ *) echo "$3" > "$here/$session.width"; echo "$ok" ;;
  wait\ --load* | stream\ *) echo "$ok" ;;
  reload*)
    [ -e "$here/lost" ] && touch "$here/$(cat "$here/$session.at").hidden"
    echo "$ok" ;;
  is\ visible)
    if [ -e "$here/shown" ]; then echo '{"success":true,"data":{"visible":true}}'
    else echo '{"success":false,"data":null}'; fi ;;
  wait\ *) if [ -e "$here/$(cat "$here/$session.at").hidden" ]; then echo '{"success":false,"data":null}'; else echo "$ok"; fi ;;
  close*) rm -f "$here/$session.saves"; echo "$ok" ;;
  cookies*) echo '{"success":true,"data":{"cookies":[]}}'; exit ;;
  *\ --clear | *\ requests\ --clear) echo "$ok" ;;
  click\ * | fill\ *)
    at=$(cat "$here/$session.at")
    if [ -e "$here/$session.dead" ]; then
      if [ "$1" = fill ]; then echo '{"success":false,"data":null}'; exit; fi
      [ -e "$here/$at+.eval" ] && go "$at+"
      echo "$ok"; exit
    fi
    next="$at~$(echo "$2" | tr -dc a-z)"
    if [ -e "$here/$next.eval" ]; then go "$next"; echo "$ok"
    else echo '{"success":false,"data":null}'; fi ;;
  *)
    file="$here/$(cat "$here/$session.at").$1"
    case "$script" in
      settle) echo '{"success":true,"data":{"result":"still"}}'; exit ;;
      saved)
        echo x >> "$here/$session.saves"
        [ -e "$here/unsaved" ] && echo > "$here/$session.saves"
        n=$(wc -l < "$here/$session.saves"); [ "$n" -gt 2 ] && n=2
        origin=http://127.0.0.1:4100
        grep -q ^4200 "$here/$session.at" && origin=http://localhost:4200
        [ -e "$here/origin" ] && origin=$(cat "$here/origin")
        [ -e "$here/open" ] && open=1 || open=0
        echo '{"success":true,"data":{"result":"{\"status\":'"$(cat "$here/status" 2>/dev/null || echo 200)"',\"origin\":\"'"$origin"'\",\"open\":'"$open"',\"kept\":\"'"$n"'\"}"}}'; exit ;;
      block) touch "$here/$session.dead"; echo "$ok"; exit ;;
      ready|step) echo '{"success":true,"data":{"result":"ready"}}'; exit ;;
      idle) echo '{"success":true,"data":{"result":"idle"}}'; exit ;;
      late) echo '{"success":true,"data":{"result":"false"}}'; exit ;;
      visit) echo '{"success":true,"data":{"result":"{\\"status\\":200,\\"at\\":\\"\\",\\"headings\\":[],\\"password\\":false}"}}'; exit ;;
      flow) echo '{"success":true,"data":{"result":"{\\"found\\":[],\\"signs\\":{},\\"view\\":\\"\\",\\"waiting\\":0,\\"failures\\":0}"}}'; exit ;;
    esac
    sed "s/:390}/:$(cat "$here/$session.width")}/" "$file"
    if [ "$1" = eval ] && [ -e "$file.now" ]; then
      cp "$file.now" "$file"; rm "$file.now"
    fi; : ;;
esac
"#;

/// A shell writes the file, so that no other thread of this test holds it open when it starts.
fn write_program(file: &Path, script: &str) -> Fine {
    let made = Command::new("sh")
        .args(["-c", "printf %s \"$2\" > \"$1\" && chmod 755 \"$1\"", "sh"])
        .arg(file)
        .arg(script)
        .status()?;
    assert!(made.success(), "{made}");
    Ok(())
}

fn new_lines(outcome: &Outcome) -> Vec<String> {
    let line = |line: String| line.replace("; find it with body > b:nth-child(1)", "");
    outcome.new_lines().into_iter().map(line).collect()
}

impl Tool {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let folder = TempFolder::create("screen-tool")?;
        let tool = Self { folder };
        write_program(&tool.path(), STAND_IN)?;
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
        let _ = fs::remove_file(self.folder.path().join(format!("{name}.seen")));
        let overflow: Vec<_> = overflow
            .iter()
            .map(|(element, pixels)| {
                serde_json::json!({"part": "footer", "element": element, "way": "body > b:nth-child(1)", "pixels": pixels})
            })
            .collect();
        let path = name.split_once('-').map_or("", |(_, path)| path);
        let path = path.split(['~', '+']).next().unwrap_or_default();
        let host = if name.starts_with("4100") { BASE } else { HEAD };
        let page = serde_json::json!({
            "status": status, "origin": host.trim_end_matches('/'), "path": format!("/{path}"), "width": 390, "isBlank": false, "isCanvas": false, "look": look.repeat(64), "shared": [],
            "parts": {"footer": {"print": {"digest": print.repeat(64)}, "elements": ["a-1", "a-2"]}}, "places": [], "overflow": overflow, "layout": [], "objects": [], "refused": [],
        });
        for (call, data) in [
            (
                "a11y",
                serde_json::json!({"violations": [], "incomplete": [], "counts": {"passes": 2}}),
            ),
            ("eval", serde_json::json!({"result": page.to_string()})),
            ("console", serde_json::json!({"messages": []})),
            ("errors", serde_json::json!({"errors": []})),
            ("network", serde_json::json!({"requests": []})),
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
    assert_eq!(
        refused(&words(
            &["/", "/a/b", "/a?b", "/a?c=%20d", "/#/users"],
            &["390", "1280"]
        )),
        vec![]
    );
    let mut with_browser = words(&["/"], &["200"]);
    with_browser.extend(["--browser", "/opt/chrome"]);
    assert_eq!(refused(&with_browser), vec![]);
    assert_eq!(refused(&words(&["/"], &[])), vec![]);
}

#[test]
fn each_bad_word_is_named() {
    assert_eq!(
        refused(&[]),
        vec![
            BadWord::Missing("--base"),
            BadWord::Missing("--head"),
            BadWord::Missing("--route"),
        ]
    );
    assert_eq!(
        refused(&words(
            &["/", "a", "/a?", "/"],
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
    let two = [&words(&["/"], &["390"])[..], &["--base", HEAD]].concat();
    assert_eq!(refused(&two), vec![BadWord::Twice("--base")]);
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
    let keep = ["--steps-keep-data"];
    assert_eq!(read(&[&both[..], &browser, &keep].concat()), vec![]);
    assert_eq!(
        read(&[&both[..], &browser, &keep, &keep].concat()),
        vec![BadWord::Twice("--steps-keep-data")]
    );
    assert_eq!(
        read(&keep),
        ["--base-digest", "--browser", "--head-digest"].map(BadWord::Missing)
    );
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
        "http://:word@127.0.0.1:3000",
        "ftp://127.0.0.1:3000",
        "http://127.0.0.1:3000/#a",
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
    let told = run(&plan(&["/a"])?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    assert!(told.judged.new_findings().is_empty());
    assert_eq!(told.judged.old_findings().len(), 1);
    assert_eq!((told.measured, told.stored), (2, 0));
    tool.page("4200-a", 200, &[("a-1", 7), ("a-2", 3)])?;
    let told = run(&plan(&["/a"])?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(
        told.new_lines(),
        vec![
            "/a at 390 px, footer: a-2 is 3 px too wide; the base does not have this fault; find it with body > b:nth-child(1)"
        ]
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
        let told = run(&plan(routes)?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
        assert!(told.alone.iter().all(|one| one.route == "/new"
            && one.why == Why::Unread(Unread::PageMissing)
            && one.app == App::Base));
        assert_eq!(told.alone.len(), 1);
        Ok(new_lines(&told))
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
        vec![
            "/new at 390 px, footer: a-1 is 7 px too wide; no base page shows this element; when a page that the change leaves alone has this part, name that page with --route too"
        ]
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
        let session = format!("he-{app}-0 ");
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
    let sockets = fs::read_to_string(tool.folder.path().join("sockets"))?;
    let folders: std::collections::BTreeSet<_> = sockets.lines().collect();
    assert_eq!(folders.len(), 2, "{folders:?}");
    for line in folders {
        let (_, folder) = line.split_once(' ').ok_or("no folder")?;
        assert!(Path::new(folder).is_absolute() && !Path::new(folder).exists());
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
    let fill = ["--state", "open", "--fill", "#name", "-x"];
    assert_eq!(read(&fill), state(BadState::Step(0)));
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
        let told = run(&plan, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
        let alone: Vec<_> = told
            .alone
            .iter()
            .map(|one| (one.app, one.why.clone()))
            .collect();
        let is_alone = !tool.folder.path().join("4100-a~menu.eval").exists();
        let expected = if is_alone {
            vec![(App::Base, Why::Step(1))]
        } else {
            vec![]
        };
        assert_eq!(alone, expected);
        Ok((new_lines(&told), told.judged.old_findings().len()))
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

fn sources(letters: [&str; 5]) -> Sources {
    let [base, head, tool, browser, program] = letters.map(|letter| letter.repeat(64));
    Sources {
        base,
        head,
        tool,
        browser,
        program,
        open: String::new(),
    }
}

fn kept_words(steps_keep_data: bool) -> Vec<String> {
    let [base, head] = ["1", "2"].map(|letter| letter.repeat(64));
    let words = [
        "--browser",
        "/chrome",
        "--base-digest",
        &base,
        "--head-digest",
        &head,
    ];
    let flag = steps_keep_data.then_some("--steps-keep-data");
    words.into_iter().chain(flag).map(String::from).collect()
}

fn state_plan(name: &str, step: &str, steps_keep_data: bool) -> Result<Plan, String> {
    let kept = kept_words(steps_keep_data);
    let mut all = words(&["/a"], &["390"]);
    let mut own: Vec<&str> = kept.iter().map(String::as_str).collect();
    own.splice(0..0, all.drain(..));
    own.extend(["--state", name, "--click", step]);
    plan_of(&own)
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
    let same = ["1", "2", "3", "4", "7"];
    let counts = |kept: &Kept<'_>| {
        run(&one, &tool.path(), Some(kept)).map(|outcome| (outcome.measured, outcome.stored))
    };
    let kept = Kept::new(&store, sources(same)).ok_or("a bad source")?;
    assert_eq!(counts(&kept), Ok((2, 0)));
    assert_eq!(counts(&kept), Ok((0, 2)));
    assert_eq!(taken(&one, same)?, 0);
    assert_eq!(taken(&one, ["5", "2", "3", "4", "7"])?, 2);
    assert_eq!(taken(&one, ["1", "6", "3", "4", "7"])?, 2);
    assert_eq!(taken(&one, ["1", "2", "5", "4", "7"])?, 4);
    assert_eq!(taken(&one, ["1", "2", "3", "5", "7"])?, 4);
    assert_eq!(taken(&one, ["1", "2", "3", "4", "8"])?, 4);
    assert_eq!(taken(&one, ["1", "1", "3", "4", "7"])?, 0);
    let new_app = |letters, app: &str| -> Result<bool, Box<dyn std::error::Error>> {
        fs::remove_file(tool.folder.path().join("calls"))?;
        assert_eq!(taken(&one, letters)?, 2);
        let calls = tool.calls()?;
        let mut opened = calls.lines().filter(|call| call.contains(" open http"));
        Ok(opened.all(|call| call.contains(app)))
    };
    assert!(new_app(["9", "2", "3", "4", "7"], "-base-0 ")?);
    assert!(new_app(["1", "a", "3", "4", "7"], "-head-0 ")?);
    let both = plan(&["/a", "/b"])?;
    assert_eq!(taken(&both, same)?, 4);
    assert_eq!(taken(&both, same)?, 0);
    let wide = plan_of(&words(&["/a"], &["390", "1280"]))?;
    assert_eq!(taken(&wide, same)?, 4);
    assert_eq!(taken(&wide, same)?, 0);
    let state = |name, step| state_plan(name, step, true);
    assert_eq!(taken(&state("open", "menu")?, same)?, 4);
    assert_eq!(taken(&state("open", "menu")?, same)?, 0);
    assert_eq!(taken(&state("open", "list")?, same)?, 4);
    assert_eq!(taken(&state("wide", "list")?, same)?, 4);
    assert_eq!(taken(&state("open", "list")?, same)?, 0);
    assert_eq!(taken(&state("wide", "list")?, same)?, 0);
    let turned = ["2", "1", "3", "4", "7"];
    assert_eq!(taken(&state("open", "menu")?, turned)?, 2);
    let unsafe_state = state_plan("open", "menu", false)?;
    assert_eq!(taken(&unsafe_state, same)?, 2);
    assert_eq!(taken(&unsafe_state, same)?, 2);
    Ok(())
}

#[test]
fn each_plain_page_is_measured_before_the_first_step() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a", "4100-b", "4200-b"] {
        tool.page(name, 200, &[])?;
        tool.state(&format!("{name}~menu"), "b", &[])?;
    }
    let mut words = words(&["/a"], &["390", "1280"]);
    words.extend(OPEN.into_iter().chain(["--route", "/b"]).chain(OPEN));
    run(&plan_of(&words)?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    let calls = tool.calls()?;
    for app in ["-base-0 ", "-head-0 "] {
        let own: Vec<&str> = calls.lines().filter(|call| call.contains(app)).collect();
        let audits = |calls: &[&str]| calls.iter().filter(|call| call.contains(" a11y")).count();
        let first = own.iter().position(|call| call.contains(" click "));
        let (plain, states) = own.split_at(first.ok_or("no click")?);
        assert_eq!((audits(plain), audits(states)), (4, 4));
    }
    Ok(())
}

#[test]
fn a_click_that_changes_only_the_look_of_the_pointed_element_is_not_a_state() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a"] {
        tool.page(name, 200, &[])?;
        tool.state(&format!("{name}~menu"), "b", &[])?;
    }
    let plan = plan_of(&[&words(&["/a"], &["390"])[..], &OPEN].concat())?;
    assert!(run(&plan, &tool.path(), None).is_ok());
    tool.state("4200-a+", "b", &[])?;
    let missed = NotMeasured {
        app: App::Head,
        route: "/a".into(),
        state: Some("open".into()),
        width: 390,
        why: Why::SameAsPlain,
    };
    let line = missed.to_string();
    assert!(
        line.starts_with("head /a in state open at 390 px: "),
        "{line}"
    );
    let dead = Err(Stopped::NotMeasured(vec![missed]));
    assert_eq!(run(&plan, &tool.path(), None), dead);
    tool.state("4200-a+", "c", &[])?;
    assert!(run(&plan, &tool.path(), None).is_ok());
    // The click goes to a view that looks like the plain page, so it is not dead.
    tool.state("4200-a~menu", "a", &[])?;
    assert!(run(&plan, &tool.path(), None).is_ok());
    tool.state("4200-a~menu", "b", &[])?;
    let store = Store::new(tool.folder.path().join("store"));
    let kept = Kept::new(&store, sources(["1", "2", "3", "4", "7"])).ok_or("a bad source")?;
    tool.state("4200-a+", "b", &[])?;
    let safe = state_plan("open", "menu", true)?;
    assert_eq!(run(&safe, &tool.path(), Some(&kept)), dead);
    assert_eq!(run(&safe, &tool.path(), Some(&kept)), dead);
    let turned = Kept::new(&store, sources(["2", "1", "3", "4", "7"])).ok_or("a bad source")?;
    assert_eq!(run(&safe, &tool.path(), Some(&turned)), dead);
    tool.state("4200-a~menu~name", "b", &[])?;
    tool.state("4100-a~menu~name", "b", &[])?;
    let fill = [
        &words(&["/a"], &["390"])[..],
        &OPEN,
        &["--fill", "name", "x"],
    ]
    .concat();
    assert!(run(&plan_of(&fill)?, &tool.path(), None).is_ok());
    Ok(())
}

#[test]
fn a_page_that_is_not_the_same_each_time_proves_no_state() -> Fine {
    let fill = ["--state", "open", "--fill", "menu", "x"];
    for (steps, page) in [(&OPEN[..], "4200-a+"), (&fill, "4200-a")] {
        let tool = Tool::new()?;
        for name in ["4100-a", "4200-a"] {
            tool.page(name, 200, &[])?;
            tool.state(&format!("{name}~menu"), "b", &[])?;
        }
        let plan = plan_of(&[&words(&["/a"], &["390"])[..], steps].concat())?;
        assert!(run(&plan, &tool.path(), None).is_ok(), "{page}");
        let file = |end: &str| tool.folder.path().join(format!("{page}.eval{end}"));
        for (look, end) in [("e", ".next.next"), ("d", ".next"), ("c", "")] {
            tool.state(page, look, &[])?;
            if !end.is_empty() {
                fs::rename(file(""), file(end))?;
            }
        }
        let Err(Stopped::NotMeasured(missed)) = run(&plan, &tool.path(), None) else {
            return Err("a pass".into());
        };
        let causes: Vec<Why> = missed.iter().map(|one| one.why.clone()).collect();
        assert_eq!(causes, [Why::Unstable(vec![])], "{page}");
    }
    Ok(())
}

#[test]
fn a_state_of_the_base_with_another_failure_than_a_step_is_never_dropped() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a"] {
        tool.page(name, 200, &[])?;
        tool.state(&format!("{name}~menu"), "b", &[])?;
    }
    fs::write(tool.folder.path().join("4100-a~menu.a11y"), "not json")?;
    let plan = plan_of(&[&words(&["/a"], &["390"])[..], &OPEN].concat())?;
    let missed = NotMeasured {
        app: App::Base,
        route: "/a".into(),
        state: Some("open".into()),
        width: 390,
        why: Why::Unread(Unread::AnswerForm),
    };
    assert_eq!(
        run(&plan, &tool.path(), None),
        Err(Stopped::NotMeasured(vec![missed]))
    );
    Ok(())
}

#[test]
fn one_screen_takes_these_calls_and_a_failure_of_any_of_them_is_never_a_pass() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a"] {
        tool.page(name, 200, &[])?;
        tool.state(&format!("{name}~menu"), "b", &[])?;
    }
    let [base, head] = ["1", "2"].map(|letter| letter.repeat(64));
    let mut words = words(&["/a"], &["1280"]);
    words.extend(["--browser", "/opt/chrome", "--steps-keep-data"]);
    words.extend(["--base-digest", &base, "--head-digest", &head]);
    words.extend(OPEN);
    let plan = plan_of(&words)?;
    assert!(run(&plan, &tool.path(), None).is_ok());
    let start = "he-head-0 [/opt/chrome] ";
    let calls = tool.calls()?;
    let mut own: Vec<&str> = calls
        .lines()
        .filter_map(|line| line.strip_prefix(start))
        .collect();
    // The requests are read until no new one came for some time, and once more when the page has no work left.
    own.dedup_by(|one, before| one == before && *one == "network requests");
    let show = [
        "close",
        "open about:blank",
        "stream disable",
        "set viewport 1280 900",
        "open http://localhost:4200/a",
        "wait --load load",
        "network requests",
        "eval --stdin idle",
        "network requests",
        "eval --stdin visit",
    ];
    let end = [
        "eval --stdin settle",
        "eval --stdin late",
        "eval --stdin page",
        "a11y --tags wcag2a,wcag2aa,wcag21a,wcag21aa,wcag22aa",
        "eval --stdin page",
        "console",
        "errors",
        "network requests",
    ];
    let steps = [
        "eval --stdin step",
        "click menu",
        "wait --load load",
        "network requests",
        "eval --stdin idle",
        "network requests",
    ];
    let dead = ["eval --stdin settle", "eval --stdin page"];
    let media = [
        "set media light reduced-motion",
        "eval --stdin flow",
        "set media light",
    ];
    // The state is opened once more with its requests for data held, and read before, during and after each step.
    let quiet = "wait --fn window.hardEngFlow.isQuiet()";
    let held = [
        "eval --stdin visit",
        "eval --stdin page",
        quiet,
        "eval --stdin visit",
        "eval --stdin page",
        "eval --stdin page",
        "eval --stdin flow",
        "eval --stdin step",
        "click menu",
        "wait 100",
        "eval --stdin flow",
        "eval --stdin page",
        quiet,
        "eval --stdin flow",
        "eval --stdin page",
        "eval --stdin flow",
    ];
    // The headings of the first opening are read again when its timers have run.
    let again = ["eval --stdin ready", "eval --stdin visit"];
    let plain = [&show[..], &again, &end, &media].concat();
    let state = [
        &show[..],
        &again,
        &["eval --stdin block"],
        &steps,
        &dead,
        &show,
        &steps,
        &end,
        &media,
        // Its requests for data are held, so only the others are waited for.
        &show[..show.len() - 1],
        &held,
    ]
    .concat();
    // With digests each screen is measured two times, to see that it is the same.
    let expected = [&plain[..], &plain, &state, &state, &["close"]].concat();
    assert_eq!(own, expected);
    let each: BTreeSet<&str> = own.into_iter().collect();
    for call in each.into_iter().filter(|call| *call != "close") {
        fs::write(tool.folder.path().join("fail"), format!("^{call} *$"))?;
        assert!(run(&plan, &tool.path(), None).is_err(), "{call}");
    }
    Ok(())
}

#[test]
fn a_browser_that_does_not_start_is_named() -> Fine {
    let tool = Tool::new()?;
    fs::write(tool.folder.path().join("fail"), "about:blank")?;
    let Err(Stopped::NotMeasured(missed)) = run(&plan(&["/a"])?, &tool.path(), None) else {
        return Err("a pass".into());
    };
    let causes: Vec<Why> = missed.iter().map(|one| one.why.clone()).collect();
    assert_eq!(causes, vec![Why::NoBrowser(NoBrowser::Other); 2]);
    Ok(())
}

#[test]
fn a_tool_that_does_not_end_after_its_answer_is_ended() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[])?;
    tool.page("4200-a", 200, &[])?;
    fs::write(tool.folder.path().join("linger"), "")?;
    let start = Instant::now();
    assert!(run(&plan(&["/a"])?, &tool.path(), None).is_ok());
    assert!(start.elapsed() < Duration::from_secs(25));
    Ok(())
}

#[test]
fn a_route_is_opened_and_compared_as_a_browser_writes_it() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a%20b%23c", "4200-a%20b%23c"] {
        tool.page(name, 200, &[])?;
    }
    run(&plan(&["/a b#c"])?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    assert!(
        tool.calls()?
            .contains("open http://127.0.0.1:4100/a%20b%23c\n")
    );
    Ok(())
}

#[test]
fn a_damaged_or_unstable_capture_is_never_used() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[])?;
    tool.page("4200-a", 200, &[])?;
    let folder = tool.folder.path().join("store");
    let store = Store::new(folder.clone());
    let kept = Kept::new(&store, sources(["1", "2", "3", "4", "7"])).ok_or("a bad source")?;
    let one = plan(&["/a"])?;
    let page = fs::read_to_string(tool.folder.path().join("4200-a.eval"))?;
    let other = page.replace(&"a".repeat(64), &"c".repeat(64));
    assert_ne!(page, other);
    let file = |end: &str| tool.folder.path().join(format!("4200-a.eval.next{end}"));
    fs::write(file(""), other)?;
    fs::write(
        file(".next"),
        page.replace(&"a".repeat(64), &"d".repeat(64)),
    )?;
    assert_eq!(
        run(&one, &tool.path(), Some(&kept)),
        Err(Stopped::NotMeasured(vec![NotMeasured {
            app: App::Head,
            route: "/a".into(),
            state: None,
            width: 390,
            why: Why::Unstable(vec![]),
        }]))
    );
    let count = || tool.calls().map(|calls| calls.matches(" a11y").count());
    assert_eq!(count()?, 5);
    assert!(run(&one, &tool.path(), Some(&kept)).is_ok());
    assert_eq!(count()?, 7);
    for entry in fs::read_dir(&folder)? {
        for file in fs::read_dir(entry?.path())? {
            fs::write(file?.path(), "{}")?;
        }
    }
    assert!(run(&one, &tool.path(), Some(&kept)).is_ok());
    assert_eq!(count()?, 11);
    Ok(())
}

#[test]
fn two_of_three_captures_that_agree_count_and_three_that_differ_are_no_pass() -> Fine {
    let kept = kept_words(false);
    let mut own = words(&["/a"], &["390"]);
    own.extend(kept.iter().map(String::as_str));
    let plan = plan_of(&own)?;
    let told = |takes: [&[(&str, u32)]; 3]| -> Result<_, Box<dyn std::error::Error>> {
        let tool = Tool::new()?;
        tool.page("4100-a", 200, &[])?;
        let file = |end: &str| tool.folder.path().join(format!("4200-a.eval{end}"));
        for (faults, end) in takes.into_iter().rev().zip([".next.next", ".next", ""]) {
            tool.page("4200-a", 200, faults)?;
            if !end.is_empty() {
                fs::rename(file(""), file(end))?;
            }
        }
        Ok(run(&plan, &tool.path(), None))
    };
    let (clean, wide): (&[_], &[_]) = (&[], &[("a-1", 7)]);
    let seen = told([wide, clean, wide])?.map(|told| told.new_lines().len());
    assert_eq!(seen, Ok(1));
    let seen = told([clean, wide, clean])?.map(|told| told.new_lines().len());
    assert_eq!(seen, Ok(0));
    let causes = causes(told([clean, wide, &[("a-1", 9)]])?)?;
    assert_eq!(causes, [Why::Unstable(vec![])]);
    Ok(())
}

/// The look after a dead click is taken once in each capture, or two times when there is one capture only.
#[test]
fn a_page_that_looks_different_after_each_dead_click_is_no_pass() -> Fine {
    let told = |looks: [&str; 3], kept: &[String]| -> Result<_, Box<dyn std::error::Error>> {
        let tool = Tool::new()?;
        for name in ["4100-a", "4200-a"] {
            tool.page(name, 200, &[])?;
            tool.state(&format!("{name}~menu"), "b", &[])?;
        }
        let file = |end: &str| tool.folder.path().join(format!("4200-a+.eval{end}"));
        for (look, end) in looks.into_iter().rev().zip([".next.next", ".next", ""]) {
            tool.state("4200-a+", look, &[])?;
            if !end.is_empty() {
                fs::rename(file(""), file(end))?;
            }
        }
        let mut own = [&words(&["/a"], &["390"])[..], &OPEN].concat();
        own.extend(kept.iter().map(String::as_str));
        Ok(run(&plan_of(&own)?, &tool.path(), None))
    };
    let kept = kept_words(true);
    assert!(told(["c", "c", "c"], &kept)?.is_ok());
    assert!(told(["c", "d", "c"], &kept)?.is_ok());
    for (looks, more) in [(["c", "d", "e"], &kept[..]), (["c", "d", "d"], &[])] {
        let causes = causes(told(looks, more)?)?;
        assert_eq!(causes, [Why::Unstable(vec![])], "{looks:?}");
    }
    Ok(())
}

#[test]
fn a_source_that_is_not_a_digest_keeps_nothing() {
    let store = Store::new(PathBuf::from("none"));
    for bad in 0..5 {
        let mut letters = ["1", "2", "3", "4", "7"];
        letters[bad] = "x";
        assert!(Kept::new(&store, sources(letters)).is_none());
    }
}

fn causes(told: Result<Outcome, Stopped>) -> Result<Vec<Why>, String> {
    match told {
        Err(Stopped::NotMeasured(missed)) => Ok(missed.into_iter().map(|one| one.why).collect()),
        other => Err(format!("{other:?}")),
    }
}

/// #1044: the tool does not ask again, because the lost command can have run. A page that is only opened can be opened again.
#[test]
fn a_lost_answer_is_asked_again_one_time_and_only_when_no_step_can_have_changed_data() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a"] {
        tool.page(name, 200, &[])?;
        tool.state(&format!("{name}~menu"), "b", &[])?;
    }
    let lose = |app: &str, lines: &str| {
        fs::write(tool.folder.path().join(format!("he-{app}-0.lose")), lines)
    };
    let lost = vec![Why::Unread(Unread::AnswerLost)];
    let one = plan(&["/a"])?;
    for call in ["open http", "a11y", "network", "eval --stdin page"] {
        lose("head", &format!("{call}\n"))?;
        assert!(run(&one, &tool.path(), None).is_ok(), "{call}");
        lose("head", &format!("{call}\n{call}\n"))?;
        assert_eq!(causes(run(&one, &tool.path(), None))?, lost, "{call}");
    }
    let state = |more: &[&str]| plan_of(&[&words(&["/a"], &["390"])[..], &OPEN, more].concat());
    lose("base", "click\n")?;
    assert_eq!(causes(run(&state(&[])?, &tool.path(), None))?, lost);
    let kept = kept_words(true);
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    lose("base", "click\n")?;
    assert!(run(&state(&kept)?, &tool.path(), None).is_ok());
    Ok(())
}

/// #1438: the findings of one capture and its look come from one state of the page.
#[test]
fn a_page_that_changes_between_the_audit_and_the_measure_is_measured_again() -> Fine {
    let tool = Tool::new()?;
    tool.page("4100-a", 200, &[])?;
    let file = |end: &str| tool.folder.path().join(format!("4200-a.eval{end}"));
    let loading = |end: &str| -> Fine {
        tool.looked_page("4200-a", 200, &[("a-1", 9)], "e", "c")?;
        Ok(fs::rename(file(""), file(end))?)
    };
    tool.page("4200-a", 200, &[])?;
    let content = fs::read(file(""))?;
    loading(".now")?;
    fs::rename(file(".now"), file(""))?;
    fs::write(file(".now"), &content)?;
    let told = run(&plan(&["/a"])?, &tool.path(), None).map_err(|why| format!("{why:?}"))?;
    assert_eq!(new_lines(&told), Vec::<String>::new());
    assert_eq!(told.changed, vec![]);
    let audits = tool.calls()?.matches("head-0 a11y").count();
    assert_eq!(audits, 2);
    Ok(())
}

/// #1487: a machine that lacks a part gets the name of the part.
#[test]
fn a_browser_that_lacks_a_library_or_a_sandbox_is_told_by_name() -> Fine {
    let cases = [
        (
            "driver_failed_to_start: Chrome stderr:\n  /none/chrome: error while loading shared libraries: libnspr4.so: cannot open shared object file",
            "lacks libnspr4.so;",
        ),
        (
            "driver_failed_to_start: Chrome stderr:\n  [1:1:FATAL:host.cc(128)] No usable sandbox! If you",
            "no sandbox",
        ),
        (
            "engine_not_installed: Chrome not found",
            "because there is none",
        ),
        ("something else", "the browser did not start"),
    ];
    let tool = Tool::new()?;
    for (error, wanted) in cases {
        let answer = serde_json::json!({"success": false, "data": null, "error": error});
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/calls\"\ncat <<'END'\n{answer}\nEND\n"
        );
        write_program(&tool.path(), &script)?;
        let Err(Stopped::NotMeasured(missed)) = run(&plan(&["/a"])?, &tool.path(), None) else {
            return Err("a pass".into());
        };
        for one in missed {
            assert!(one.to_string().contains(wanted), "{one}");
        }
        assert!(tool.calls()?.ends_with(" close\n"));
    }
    Ok(())
}

/// #1130: the call and the start of its answer tell where the bytes come from.
#[test]
fn an_answer_that_is_no_text_is_told_with_its_call_and_its_start() -> Fine {
    let tool = Tool::new()?;
    write_program(&tool.path(), "#!/bin/sh\nprintf 'PNG \\317\\372 raw'\n")?;
    let Err(Stopped::NotMeasured(missed)) = run(&plan(&["/a"])?, &tool.path(), None) else {
        return Err("a pass".into());
    };
    assert_eq!(missed.len(), 2);
    for one in missed {
        let line = one.to_string();
        assert!(line.contains("open about:blank"), "{line}");
        assert!(line.contains(r"PNG \xcf\xfa raw"), "{line}");
    }
    Ok(())
}

/// #1513: one run names each problem of each screen.
#[test]
fn a_screen_that_is_not_measured_does_not_hide_the_faults_of_the_others() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a", "4200-b", "4100-c", "4200-d"] {
        let status = if name.ends_with('c') { 500 } else { 200 };
        let overflow: &[_] = if name.starts_with("42") {
            &[("a-1", 7)]
        } else {
            &[]
        };
        tool.page(name, status, overflow)?;
    }
    tool.page("4200-c", 200, &[("a-1", 7)])?;
    tool.page("4100-b", 200, &[("a-1", 7)])?;
    tool.page("4100-d", 200, &[])?;
    tool.page("4200-d", 503, &[])?;
    let told = run(&plan(&["/a", "/b", "/c", "/d"])?, &tool.path(), None);
    let Err(Stopped::AlsoNew(missed, known)) = told else {
        return Err(format!("{told:?}").into());
    };
    let missed: Vec<_> = missed
        .iter()
        .map(|one| (one.app, one.route.as_str()))
        .collect();
    assert_eq!(missed, [(App::Base, "/c"), (App::Head, "/d")]);
    assert_eq!(known.len(), 1, "{known:?}");
    assert!(known[0].starts_with("/a at 390 px, footer: a-1 is 7 px too wide"));
    Ok(())
}

/// #1046: a page can change with no fault, and the change is told by its place.
#[test]
fn each_screen_that_looks_different_from_the_base_is_named() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a", "4100-b", "4100-c", "4200-c"] {
        tool.page(name, 200, &[])?;
    }
    tool.state("4200-b", "d", &[])?;
    let told = run(&plan(&["/a", "/b", "/c"])?, &tool.path(), None);
    let told = told.map_err(|why| format!("{why:?}"))?;
    assert_eq!(told.changed, [("/b".to_owned(), None, 390)]);
    assert!(told.judged.new_findings().is_empty());
    Ok(())
}

const SIGN_IN: [&str; 6] = ["--sign-in", "member", "/in", "--fill", "who", "ann"];

fn signed(role: &str, more: &[&str]) -> Result<Plan, String> {
    let kept = kept_words(false);
    let kept: Vec<&str> = kept.iter().map(String::as_str).collect();
    let member = [&SIGN_IN[..], &["--see", "mine", "--as", role]].concat();
    let is_out = role == "none";
    plan_of(
        &[
            if is_out {
                &["--as", "none"]
            } else {
                &member[..]
            },
            &words(&["/a"], &["390"]),
            more,
            &kept,
        ]
        .concat(),
    )
}

/// #1525: a stored capture of one role is never the capture of another one.
#[test]
fn a_signed_out_capture_is_never_used_for_a_signed_in_one() -> Fine {
    let tool = Tool::new()?;
    for name in [
        "4100-a",
        "4200-a",
        "4100-in",
        "4200-in",
        "4100-in~who",
        "4200-in~who",
    ] {
        tool.page(name, 200, &[])?;
    }
    let store = Store::new(tool.folder.path().join("store"));
    let kept = Kept::new(&store, sources(["1", "2", "3", "4", "7"])).ok_or("a bad source")?;
    let taken = |plan: Result<Plan, String>| -> Result<_, Box<dyn std::error::Error>> {
        let told = run(&plan?, &tool.path(), Some(&kept)).map_err(|why| format!("{why:?}"))?;
        Ok((told.measured, told.stored))
    };
    assert_eq!(taken(signed("none", &[]))?, (2, 0));
    assert_eq!(taken(signed("member", &[]))?, (2, 0));
    assert_eq!(taken(signed("member", &["--see", "b"]))?, (2, 0));
    assert_eq!(taken(signed("member", &[]))?, (0, 2));
    assert_eq!(taken(signed("none", &[]))?, (0, 2));
    let calls = tool.calls()?;
    let order = [
        "stream disable",
        "open http://localhost:4200/in",
        "is visible mine",
        "fill who ann",
        "wait mine",
        "network requests --clear",
        "open http://localhost:4200/a",
    ];
    let own: Vec<&str> = calls
        .lines()
        .filter(|line| line.starts_with("he-head-0 "))
        .filter_map(|line| Some(line.split_once("] ")?.1))
        .filter(|call| order.contains(call))
        .collect();
    let first = own
        .iter()
        .position(|call| *call == order[1])
        .ok_or("no sign-in")?;
    assert_eq!(own[first - 1..first + 6], order);
    let modes = fs::read_to_string(tool.folder.path().join("modes"))?;
    assert!(modes.lines().all(|mode| mode == "drwx------"), "{modes}");
    Ok(())
}

#[test]
fn a_sign_in_that_fails_or_a_page_without_its_element_is_never_a_pass() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a", "4100-in", "4200-in"] {
        tool.page(name, 200, &[])?;
    }
    let member = signed("member", &["--see", "b"])?;
    let step = Why::SignIn(NoSignIn::Step(1));
    assert_eq!(causes(run(&member, &tool.path(), None))?, vec![step; 2]);
    for name in ["4100-in~who", "4200-in~who"] {
        tool.page(name, 200, &[])?;
    }
    fs::write(tool.folder.path().join("4200-a.hidden"), "")?;
    let hidden = Why::NotShown("b".into());
    assert_eq!(causes(run(&member, &tool.path(), None))?, [hidden]);
    fs::write(tool.folder.path().join("unsaved"), "")?;
    // The proof comes, and does not come again after a new opening.
    fs::write(tool.folder.path().join("fail"), "^reload")?;
    let all = causes(run(&member, &tool.path(), None))?;
    assert_eq!(all, vec![Why::Unread(Unread::ToolFailed); 2]);
    fs::remove_file(tool.folder.path().join("fail"))?;
    fs::write(tool.folder.path().join("lost"), "")?;
    let nothing = Why::SignIn(NoSignIn::SavedNothing);
    assert_eq!(causes(run(&member, &tool.path(), None))?, vec![nothing; 2]);
    Ok(())
}

/// What a route must show counts for its states too, such as after a click that signs out.
#[test]
fn a_state_that_loses_what_the_route_must_show_is_no_pass() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a"] {
        tool.page(name, 200, &[])?;
        tool.state(&format!("{name}~menu"), "b", &[])?;
        fs::write(tool.folder.path().join(format!("{name}~menu.hidden")), "")?;
    }
    let words = [&words(&["/a"], &["390"])[..], &["--see", "mine"], &OPEN].concat();
    let told = causes(run(&plan_of(&words)?, &tool.path(), None))?;
    assert_eq!(told, vec![Why::NotShown("mine".into()); 2]);
    Ok(())
}

#[test]
fn a_sign_in_that_nothing_proves_is_told_with_its_reason() -> Fine {
    let tool = Tool::new()?;
    for name in ["4100-a", "4200-a", "4100-in", "4200-in"] {
        tool.page(name, 200, &[])?;
        tool.page(&format!("{name}~who"), 200, &[])?;
    }
    let member = signed("member", &[])?;
    for (file, text, why) in [
        ("shown", "", NoSignIn::AlreadyShown),
        ("origin", "http://localhost:9", NoSignIn::OtherAddress),
        ("status", "500", NoSignIn::Page(500)),
        ("open", "", NoSignIn::StillSaving),
    ] {
        let file = tool.folder.path().join(file);
        fs::write(&file, text)?;
        let told = causes(run(&member, &tool.path(), None))?;
        assert_eq!(told, vec![Why::SignIn(why); 2]);
        fs::remove_file(file)?;
    }
    for name in ["4100-in~who.hidden", "4200-in~who.hidden"] {
        fs::write(tool.folder.path().join(name), "")?;
    }
    let told = causes(run(&member, &tool.path(), None))?;
    assert_eq!(told, vec![Why::SignIn(NoSignIn::NoProof); 2]);
    Ok(())
}

#[test]
fn each_bad_word_of_a_sign_in_is_named() {
    let bad = |more: &[&'static str], wanted: BadState| {
        let all = refused(&[&words(&["/a"], &["390"])[..], more].concat());
        assert!(all.contains(&BadWord::State(wanted)), "{more:?}: {all:?}");
    };
    bad(&["--as", "member"], BadState::NoSignIn(0));
    let named = |name, last: &[&'static str]| {
        [
            &["--as", name, "--sign-in", name, "/in", "--click", "b"][..],
            last,
        ]
        .concat()
    };
    let good = named("member", &["--see", "c"]);
    let good = [&good[..], &words(&["/a"], &["390"])].concat();
    assert_eq!(refused(&good), vec![]);
    bad(&named("member", &[]), BadState::NoProof(0));
    bad(&named("two words", &["--see", "c"]), BadState::SignIn(0));
    for element in ["", "-c", "5", " 5 "] {
        bad(&named("member", &["--see", element]), BadState::SignIn(0));
        bad(&["--see", element], BadState::StepWithNoState);
    }
    bad(
        &["--sign-in", "member", "/in", "--see", "c"],
        BadState::Unused(0),
    );
    bad(
        &["--sign-in", "none", "/in", "--click", "b"],
        BadState::SignIn(0),
    );
    bad(&["--sign-in", "member", "/in"], BadState::SignIn(0));
    bad(
        &["--sign-in", "member", "in", "--click", "b"],
        BadState::SignInRoute(0),
    );
    let twice = ["--sign-in", "member", "/in", "--click", "b"].repeat(2);
    bad(&twice, BadState::SignInTwice(1));
    let member = [
        "--sign-in",
        "member",
        "/in",
        "--click",
        "b",
        "--as",
        "member",
        "--as",
        "none",
    ];
    bad(&member, BadState::AsTwice(1));
    let none = [
        "--state",
        "open",
        "--fill-secret",
        "b",
        "HARD_ENG_NO_SUCH_NAME",
    ];
    let all = refused(&[&words(&["/a"], &["390"])[..], &none].concat());
    assert!(all.contains(&BadWord::Secret), "{all:?}");
}
