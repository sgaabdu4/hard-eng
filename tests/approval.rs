mod command;
mod scratch;

use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

type Tested = Result<(), Box<dyn Error>>;

fn text(bytes: &[u8]) -> Result<String, Box<dyn Error>> {
    Ok(String::from_utf8(bytes.to_vec())?)
}

fn git(root: &Path, args: &[&str]) -> Tested {
    let out = hard_eng::work::tool_command(Path::new("git"), root)
        .args(args)
        .output()?;
    assert!(out.status.success(), "{}", text(&out.stderr)?);
    Ok(())
}

/// One project, with the sessions that work in it.
struct Desk {
    root: PathBuf,
    data: PathBuf,
}

fn act() -> Value {
    json!({
        "act": "skip:real-service",
        "scope": "branch a",
        "question": "Skip the run against the real service?",
        "options": [
            { "label": "Yes", "consequence": "The change ships without that run." },
            { "label": "No", "consequence": "The task waits for the service." }
        ],
        "recommended": 2,
        "kind": "act"
    })
}

fn choice() -> Value {
    json!({
        "act": "layout",
        "scope": "the start page",
        "question": "Which layout?",
        "options": [
            { "label": "Grid", "consequence": "Four items in a row." },
            { "label": "List", "consequence": "One item in a row." },
            { "label": "Later", "consequence": "The page stays as it is." }
        ],
        "recommended": 2,
        "kind": "choice"
    })
}

fn with(mut record: Value, key: &str, value: &Value) -> Value {
    record[key] = value.clone();
    record
}

impl Desk {
    fn new(name: &str) -> Result<Desk, Box<dyn Error>> {
        let folder = scratch::scratch(&format!("approval-{name}"))?;
        let root = folder.join("project");
        fs::create_dir_all(&root)?;
        git(&root, &["init", "-q"])?;
        Ok(Desk {
            root,
            data: folder.join("data"),
        })
    }

    fn run_with(
        &self,
        at: &Path,
        env: &[(&str, &str)],
        args: &[&str],
        input: &str,
    ) -> Result<Output, Box<dyn Error>> {
        let mut program = command::program()?;
        program.current_dir(at).args(args);
        program.env("XDG_DATA_HOME", &self.data);
        for name in [
            "CLAUDE_CODE_SESSION_ID",
            "CODEX_SESSION_ID",
            "CODEX_THREAD_ID",
            "CLAUDE_PROJECT_DIR",
        ] {
            program.env_remove(name);
        }
        program.envs(env.iter().copied());
        let mut child = program
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.as_bytes()).ok();
        drop(stdin);
        Ok(child.wait_with_output()?)
    }

    /// The printed text and whether the command passed.
    fn run(&self, args: &[&str], input: &str) -> Result<(String, bool), Box<dyn Error>> {
        let env = [("CLAUDE_CODE_SESSION_ID", "s1")];
        let out = self.run_with(&self.root, &env, args, input)?;
        let printed = text(&out.stdout)? + &text(&out.stderr)?;
        Ok((printed, out.status.success()))
    }

    /// Asks in the session `s1` and gives the id.
    fn ask(&self, record: &Value) -> Result<String, Box<dyn Error>> {
        let (printed, passed) = self.run(&["ask"], &record.to_string())?;
        assert!(passed && printed.contains(" is open."), "{printed}");
        let id = printed.split_whitespace().nth(3).ok_or("no id")?;
        Ok(id.to_owned())
    }

    fn event(&self, input: &Value) -> Result<String, Box<dyn Error>> {
        self.event_at(&self.root, input)
    }

    /// The line that the agent gets for one event, or nothing.
    fn event_at(&self, at: &Path, input: &Value) -> Result<String, Box<dyn Error>> {
        let out = self.run_with(at, &[], &["hook"], &input.to_string())?;
        assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr)?);
        if out.stdout.is_empty() {
            return Ok(String::new());
        }
        let reply: Value = serde_json::from_slice(&out.stdout)?;
        let line = reply["hookSpecificOutput"]["additionalContext"].as_str();
        let line = line.ok_or("no line")?.to_owned();
        let expected = json!({ "hookSpecificOutput": {
            "hookEventName": input["hook_event_name"],
            "additionalContext": line,
        }});
        assert_eq!(reply, expected);
        Ok(line)
    }

    fn message(&self, session: &str, words: &str) -> Value {
        json!({
            "session_id": session,
            "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
            "transcript_path": self.transcript(),
            "cwd": self.root,
            "permission_mode": "default",
            "hook_event_name": "UserPromptSubmit",
            "prompt": words,
        })
    }

    fn transcript(&self) -> PathBuf {
        self.data.join("transcript.jsonl")
    }

    fn say(&self, words: &str) -> Result<String, Box<dyn Error>> {
        self.event(&self.message("s1", words))
    }

    /// The line of `hard-eng answers --id`, and whether it is a yes.
    fn state(&self, id: &str) -> Result<(String, bool), Box<dyn Error>> {
        self.run(&["answers", "--id", id], "")
    }

    /// Asserts the first word after the id, and that only a yes passes.
    fn holds(&self, id: &str, word: &str) -> Tested {
        let (line, passed) = self.state(id)?;
        assert!(line.starts_with(&format!("{id}: {word}")), "{line}");
        assert_eq!(passed, ["yes", "chosen"].contains(&word), "{line}");
        assert!(line.contains(" Next step: "), "{line}");
        assert_eq!(line.lines().count(), 1, "{line}");
        Ok(())
    }

    fn files(&self) -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let mut found = Vec::new();
        let mut open = vec![self.data.join("hard-eng/answers")];
        while let Some(folder) = open.pop() {
            for entry in fs::read_dir(folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    open.push(path);
                } else {
                    found.push(path);
                }
            }
        }
        Ok(found)
    }

    fn file(&self, end: &str) -> Result<PathBuf, Box<dyn Error>> {
        let files = self.files()?;
        let found = files
            .into_iter()
            .find(|path| path.extension().is_some_and(|name| name == end));
        Ok(found.ok_or("no such file")?)
    }
}

#[test]
fn a_question_is_printed_with_numbers_and_the_mark_of_the_program() -> Tested {
    let desk = Desk::new("text")?;
    let (printed, passed) = desk.run(&["ask"], &choice().to_string())?;
    assert!(passed, "{printed}");
    let id = printed.split_whitespace().nth(3).ok_or("no id")?;
    let (head, person) = printed.split_once("\n\n").ok_or("no text")?;
    assert!(
        head.contains(&format!("`hard-eng answers --id {id}`")),
        "{head}"
    );
    assert_eq!(
        person,
        format!(
            "Which layout? (question {id})\n1. Grid: Four items in a row.\n2. List (recommended): One item in a row.\n3. Later: The page stays as it is.\nIt covers: layout, for the start page.\nAnswer with the number or the words of an option.\n"
        )
    );
    desk.holds(id, "open")?;
    let (again, _) = desk.run(&["ask", "--id", id], "")?;
    assert_eq!(again, printed, "the step of an open question works");
    Ok(())
}

#[test]
fn a_record_that_is_no_question_is_refused_and_the_printed_record_works() -> Tested {
    let desk = Desk::new("form")?;
    let option = |label: &str| json!({ "label": label, "consequence": "c" });
    let rows = [
        (json!("words"), "not a record"),
        (with(act(), "answer", &json!("yes")), "unknown field"),
        (with(act(), "act", &json!("")), "`act` is empty"),
        (
            with(act(), "act", &json!("standing:recommended")),
            "is kept for",
        ),
        (with(act(), "scope", &json!("a\nb")), "a line end"),
        (with(act(), "question", &json!("a\u{1b}[2Jb")), "not seen"),
        (with(act(), "question", &json!("a\u{202e}b")), "not seen"),
        (with(act(), "question", &json!("a\u{3164}b")), "not seen"),
        (with(act(), "question", &json!("a\u{e0041}b")), "not seen"),
        (with(act(), "question", &json!("a\u{34f}b")), "not seen"),
        (with(act(), "scope", &json!("This task")), "each later task"),
        (
            with(act(), "scope", &json!("this branch")),
            "each later task",
        ),
        (
            with(act(), "question", &json!("a".repeat(1001))),
            "more than 1000",
        ),
        (
            with(act(), "question", &json!("a".repeat(20_000))),
            "more than 16384 bytes",
        ),
        (
            with(act(), "recommended", &json!(0)),
            "not the number of an option",
        ),
        (
            with(act(), "recommended", &json!(3)),
            "not the number of an option",
        ),
        (with(act(), "options", &json!([option("Yes")])), "2 to 4"),
        (
            with(
                act(),
                "options",
                &json!([
                    option("Yes"),
                    option("a"),
                    option("b"),
                    option("c"),
                    option("d")
                ]),
            ),
            "2 to 4",
        ),
        (
            with(act(), "options", &json!([option("No"), option("Yes")])),
            "yes in option 1 only",
        ),
        (
            with(
                act(),
                "options",
                &json!([option("Yes"), option("Yes, all")]),
            ),
            "yes in option 1 only",
        ),
        (
            with(
                choice(),
                "options",
                &json!([option("Grid"), option("grid.")]),
            ),
            "two options",
        ),
        (
            with(choice(), "options", &json!([option("Grid"), option("1")])),
            "is a number",
        ),
        (
            with(
                choice(),
                "options",
                &json!([option("Grid"), option("No grid")]),
            ),
            "is an `act`",
        ),
        (
            with(
                choice(),
                "options",
                &json!([option("Grid"), option("List (Recommended)")]),
            ),
            "the program adds that mark",
        ),
    ];
    for (record, why) in rows {
        let (printed, passed) = desk.run(&["ask"], &record.to_string())?;
        assert!(!passed && printed.contains(why), "{why}: {printed}");
        assert!(printed.contains("Next step: "), "{printed}");
    }
    let (printed, _) = desk.run(&["ask"], "{}")?;
    let record = printed
        .split_once("A record that works: ")
        .ok_or("no record")?
        .1;
    let (record, _) = record.split_once(". In a").ok_or("no end")?;
    desk.ask(&serde_json::from_str(record)?)?;
    for id in ["00000000", "../../x"] {
        let (printed, passed) = desk.state(id)?;
        assert!(
            !passed && printed.contains("run `hard-eng answers`"),
            "{printed}"
        );
    }
    Ok(())
}

#[test]
fn only_a_number_a_label_or_a_whole_phrase_answers() -> Tested {
    let desk = Desk::new("reader")?;
    let act_rows = [
        ("yes", "yes"),
        ("Yes.", "yes"),
        ("  Sure! ", "yes"),
        ("yes, thank you", "yes"),
        ("1, please", "yes"),
        ("#1", "yes"),
        ("Yes, go ahead", "yes"),
        ("approved", "yes"),
        ("1", "yes"),
        ("option 1", "yes"),
        ("no", "no"),
        ("2", "no"),
        ("Don\u{2019}t do it.", "no"),
        ("3", "open"),
        ("0", "open"),
        ("11", "open"),
        ("yes?", "open"),
        ("yes but only on staging", "open"),
        ("yes, no", "open"),
        ("do not add the banner", "open"),
        ("the user said \"yes\"", "open"),
        ("pending", "open"),
        ("TBD", "open"),
        ("todo", "open"),
        ("awaiting", "open"),
        ("later", "open"),
        ("<place of the answer>", "open"),
    ];
    for (at, (words, word)) in act_rows.iter().enumerate() {
        let id = desk.ask(&with(act(), "scope", &json!(format!("row {at}"))))?;
        let line = desk.say(words)?;
        desk.holds(&id, word)?;
        assert_eq!(
            line.contains("no clear answer"),
            *word == "open",
            "{words}: {line}"
        );
        desk.say(&format!("{id} 2"))?;
        desk.holds(&id, "no")?;
    }
    let to_yes = with(act(), "recommended", &json!(1));
    for (at, words) in ["ok", "Agreed.", "I agree", "yes, I agree", "okay"]
        .iter()
        .enumerate()
    {
        let id = desk.ask(&with(act(), "scope", &json!(format!("to no {at}"))))?;
        desk.say(words)?;
        desk.holds(&id, "open")?;
        let id = desk.ask(&with(
            to_yes.clone(),
            "scope",
            &json!(format!("to yes {at}")),
        ))?;
        desk.say(words)?;
        desk.holds(&id, "yes")?;
    }
    let choice_rows = [
        ("grid", "chosen: \"Grid\""),
        ("yes", "chosen: \"List\""),
        ("go ahead", "chosen: \"List\""),
        ("Later", "chosen: \"Later\""),
        ("3)", "chosen: \"Later\""),
        ("no thanks", "no: "),
        ("grid or list", "open"),
    ];
    for (at, (words, word)) in choice_rows.iter().enumerate() {
        let id = desk.ask(&with(choice(), "scope", &json!(format!("page {at}"))))?;
        desk.say(words)?;
        let (state, _) = desk.state(&id)?;
        assert!(
            state.starts_with(&format!("{id}: {word}")),
            "{words}: {state}"
        );
        desk.say(&format!("{id} 1"))?;
    }
    Ok(())
}

#[test]
fn an_answer_keeps_the_words_the_time_and_the_session_in_a_private_file() -> Tested {
    let desk = Desk::new("record")?;
    let id = desk.ask(&act())?;
    let line = desk.say("Yes, go ahead!")?;
    assert!(
        line.starts_with("Hard Eng stored the answer of the person"),
        "{line}"
    );
    let file = desk.file("answer")?;
    let mut record: Value = serde_json::from_str(&fs::read_to_string(&file)?)?;
    let at = record["at"].take().as_u64().ok_or("no time")?;
    let digest = record["digest"].take();
    assert!(
        digest
            .as_str()
            .is_some_and(|all| all.len() == 64 && all.starts_with(&id))
    );
    assert_eq!(
        record,
        json!({
            "id": id, "digest": null,
            "verdict": { "option": 1 }, "words": "Yes, go ahead!", "at": null,
            "host": "claude-code", "session": "s1",
        })
    );
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let age = now
        .as_millis()
        .checked_sub(u128::from(at))
        .ok_or("a time to come")?;
    assert!(age < 60_000, "{age}");
    let day = Command::new("date")
        .args(["-u", "-d", &format!("@{}", at / 1000), "+%F %T UTC"])
        .output()?;
    let (state, _) = desk.state(&id)?;
    assert!(state.contains(text(&day.stdout)?.trim()), "{state}");
    for path in desk.files()? {
        assert_eq!(
            fs::metadata(&path)?.permissions().mode() & 0o777,
            0o600,
            "{path:?}"
        );
        let folder = path.parent().ok_or("no folder")?;
        assert_eq!(fs::metadata(folder)?.permissions().mode() & 0o777, 0o700);
    }
    Ok(())
}

#[test]
fn a_question_with_an_answer_is_not_asked_again_and_a_changed_one_is() -> Tested {
    let desk = Desk::new("again")?;
    let id = desk.ask(&act())?;
    desk.say("yes")?;
    let (printed, passed) = desk.run(&["ask"], &act().to_string())?;
    assert!(
        passed && printed.starts_with("The question is not asked again."),
        "{printed}"
    );
    let changed = with(act(), "question", &json!("Skip the run for good?"));
    let other = desk.ask(&changed)?;
    assert_ne!(other, id);
    let (state, passed) = desk.state(&id)?;
    assert!(!passed && state.contains("a later question"), "{state}");
    let line = desk.say(&format!("{id} 1"))?;
    assert!(
        line.contains(&format!("took the place of question {id}")) && line.contains("Next step: "),
        "{line}"
    );
    desk.holds(&other, "open")?;
    desk.say(&format!("{other} no"))?;
    desk.holds(&other, "no")?;
    let (printed, passed) = desk.run(&["ask", "--id", &other], "")?;
    assert!(!passed && printed.contains(": no: "), "{printed}");
    assert_eq!(desk.ask(&act())?, id, "the older yes does not come back");
    desk.holds(&id, "open")?;
    Ok(())
}

#[test]
fn a_later_word_of_the_person_takes_the_place_of_a_yes() -> Tested {
    let desk = Desk::new("later")?;
    let id = desk.ask(&act())?;
    desk.say("yes")?;
    assert_eq!(
        desk.say("no")?,
        "",
        "a bare word answers no closed question"
    );
    desk.holds(&id, "yes")?;
    let line = desk.say(&format!("{id} wait for the numbers"))?;
    assert!(line.contains("no clear answer"), "{line}");
    let (state, _) = desk.state(&id)?;
    let step = state.split('`').nth(1).ok_or("no step")?;
    desk.say(&step.replace("<number>", "2"))?;
    desk.holds(&id, "no")?;
    desk.say(&format!("`{id}: yes`"))?;
    desk.holds(&id, "yes")?;
    desk.say(&format!("{} no", id.to_uppercase()))?;
    desk.holds(&id, "no")
}

#[test]
fn a_bare_answer_counts_only_in_the_first_message_after_the_question() -> Tested {
    let desk = Desk::new("first-message")?;
    let id = desk.ask(&act())?;
    let secret = "What would that cost? the word is hunter2";
    let line = desk.say(secret)?;
    assert!(line.contains("Follow the message"), "{line}");
    assert_eq!(desk.say("yes")?, "", "it answers something else");
    desk.holds(&id, "open")?;
    for file in desk.files()? {
        let text = fs::read_to_string(&file)?;
        assert!(!text.contains("hunter2"), "{file:?}");
    }
    let step = line.split('`').nth(1).ok_or("no step")?;
    let args: Vec<&str> = step.split(' ').skip(1).collect();
    desk.run(&args, "")?;
    desk.say("yes")?;
    desk.holds(&id, "yes")
}

#[test]
fn an_id_that_the_project_does_not_have_is_told_only_with_an_answer() -> Tested {
    let desk = Desk::new("foreign-id")?;
    let line = desk.say("0a1b2c3d 1")?;
    assert!(line.contains("no question 0a1b2c3d"), "{line}");
    assert_eq!(desk.say("0a1b2c3d broke the build")?, "");
    Ok(())
}

#[test]
fn with_two_open_questions_only_the_named_one_is_answered() -> Tested {
    let desk = Desk::new("two")?;
    let first = desk.ask(&act())?;
    let second = desk.ask(&choice())?;
    let line = desk.say("yes")?;
    assert!(
        line.contains("2 questions are still open")
            && line.contains(&first)
            && line.contains(&second),
        "{line}"
    );
    desk.holds(&first, "open")?;
    desk.holds(&second, "open")?;
    assert_eq!(desk.say("Fix the footer too")?, "");
    assert!(line.contains("`hard-eng ask --id "), "{line}");
    desk.say(&format!("{first} 1"))?;
    assert!(desk.state(&first)?.1);
    desk.holds(&second, "open")
}

#[test]
fn an_answer_by_id_names_what_is_still_open_and_each_line_can_answer_one() -> Tested {
    let desk = Desk::new("lines")?;
    let first = desk.ask(&act())?;
    let second = desk.ask(&choice())?;
    let line = desk.say(&format!("{first} 1"))?;
    assert!(
        line.contains("stored") && line.contains(&format!("still open ({second})")),
        "{line}"
    );
    let line = desk.say(&format!("{first} no\n\n{second} Grid\n"))?;
    assert_eq!(line.matches("stored the answer").count(), 2, "{line}");
    desk.holds(&first, "no")?;
    assert!(desk.state(&second)?.0.contains("chosen: \"Grid\""));
    Ok(())
}

#[test]
fn an_answer_by_id_in_another_project_is_told_whatever_its_words_are() -> Tested {
    let desk = Desk::new("other-project")?;
    let id = desk.ask(&choice())?;
    desk.say("1")?;
    let other = desk.root.with_file_name("other");
    fs::create_dir_all(&other)?;
    git(&other, &["init", "-q"])?;
    for words in ["no", "do not", "List"] {
        let mut input = desk.message("s1", &format!("{id} {words}"));
        input["cwd"] = json!(other);
        let line = desk.event_at(&other, &input)?;
        assert!(
            line.contains("this project has no question"),
            "{words}: {line}"
        );
    }
    let id = desk.ask(&act())?;
    let mut input = chosen(
        &desk,
        &act(),
        &json!({ "Skip the run against the real service?": "Yes" }),
        None,
    );
    input["cwd"] = json!(other);
    let line = desk.event_at(&other, &input)?;
    assert!(line.contains("stored"), "{line}");
    desk.holds(&id, "yes")
}

#[test]
fn markup_and_an_unclear_word_in_the_question_tool_end_the_time_of_a_bare_answer() -> Tested {
    let desk = Desk::new("closed")?;
    let id = desk.ask(&act())?;
    let line = desk.say("<Button> is misaligned, fix that first")?;
    assert!(line.contains("no clear answer"), "{line}");
    desk.say("yes")?;
    desk.holds(&id, "open")?;
    let id = desk.ask(&act())?;
    let answers = json!({ "Skip the run against the real service?": "first show me the diff" });
    let line = desk.event(&chosen(&desk, &act(), &answers, None))?;
    assert!(line.contains("no clear answer"), "{line}");
    desk.say("yes")?;
    desk.holds(&id, "open")
}

#[test]
fn the_question_tool_tells_that_a_later_question_took_the_place() -> Tested {
    let desk = Desk::new("tool-replaced")?;
    desk.ask(&choice())?;
    desk.ask(&with(choice(), "question", &json!("Which layout now?")))?;
    let line = desk.event(&chosen(
        &desk,
        &choice(),
        &json!({ "Which layout?": "Grid" }),
        None,
    ))?;
    assert!(line.contains("took the place"), "{line}");
    Ok(())
}

#[test]
fn an_answer_counts_in_each_worktree_and_session_of_the_project_only() -> Tested {
    let desk = Desk::new("worktree")?;
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    git(
        &desk.root,
        &[&identity[..], &["commit", "-q", "--allow-empty", "-m", "a"]].concat(),
    )?;
    git(&desk.root, &["worktree", "add", "-q", "../helper"])?;
    let helper = desk.root.with_file_name("helper");
    let env = [("CODEX_THREAD_ID", "worker")];
    let out = desk.run_with(&helper, &env, &["ask"], &act().to_string())?;
    let printed = text(&out.stdout)?;
    let id = printed.split_whitespace().nth(3).ok_or("no id")?;
    assert_eq!(
        desk.say("yes")?,
        "",
        "a bare yes belongs to the session that asked"
    );
    desk.holds(id, "open")?;
    desk.say(&format!("{id} yes"))?;
    desk.holds(id, "yes")?;
    let state = |at: &Path| desk.run_with(at, &[], &["answers", "--id", id], "");
    assert!(
        state(&helper)?.status.success(),
        "the worktree of the worker reads it"
    );
    let other = desk.root.with_file_name("other");
    fs::create_dir_all(&other)?;
    git(&other, &["init", "-q"])?;
    assert!(!state(&other)?.status.success(), "another project does not");
    Ok(())
}

#[test]
fn codex_gives_the_words_in_the_same_event_and_an_unknown_session_needs_the_id() -> Tested {
    let desk = Desk::new("codex")?;
    let codex = |session: &str, words: &str| {
        json!({
            "session_id": session, "transcript_path": null, "cwd": desk.root,
            "hook_event_name": "UserPromptSubmit", "model": "gpt-5", "turn_id": "turn-1",
            "permission_mode": "default", "prompt": words,
        })
    };
    let ask = |env: &[(&str, &str)], record: &Value| -> Result<(String, String), Box<dyn Error>> {
        let out = desk.run_with(&desk.root, env, &["ask"], &record.to_string())?;
        let printed = text(&out.stdout)?;
        let id = printed.split_whitespace().nth(3).ok_or("no id")?.to_owned();
        Ok((id, printed))
    };
    let (id, _) = ask(&[("CODEX_THREAD_ID", "c1")], &act())?;
    assert_ne!(desk.event(&codex("c1", "yes"))?, "");
    desk.holds(&id, "yes")?;
    let record: Value = serde_json::from_str(&fs::read_to_string(desk.file("answer")?)?)?;
    assert_eq!(record["host"], "codex");
    for env in [
        &[][..],
        &[("CODEX_THREAD_ID", "c1"), ("CLAUDE_CODE_SESSION_ID", "s1")],
    ] {
        let (id, printed) = ask(
            env,
            &with(act(), "scope", &json!(format!("{} names", env.len()))),
        )?;
        assert!(
            printed.contains("only an answer with the id counts"),
            "{printed}"
        );
        desk.event(&codex("c1", "yes"))?;
        desk.say("yes")?;
        desk.holds(&id, "open")?;
        desk.event(&codex("c1", &format!("{id} 1")))?;
        desk.holds(&id, "yes")?;
    }
    Ok(())
}

#[test]
fn a_message_that_no_person_typed_answers_nothing() -> Tested {
    let desk = Desk::new("notice")?;
    let id = desk.ask(&act())?;
    for words in [
        "<task-notification>\n<task-id>b1</task-id>\n<summary>yes</summary>\n</task-notification>",
        "Another Claude session sent a message:\n<cross-session-message from=\"x\">\nyes\n</cross-session-message>",
        "<cross-session-message from=\"x\">\nyes\n</cross-session-message>",
        "[app: the agent in thread t1 sent this message, not the user.] yes",
        "[12:00] <system-reminder>yes</system-reminder>",
        "",
    ] {
        assert_eq!(desk.say(words)?, "", "{words}");
        desk.holds(&id, "open")?;
    }
    for opening in [
        "[MESSAGE FROM NON-USER SOURCE - NOT USER INPUT]",
        "[SYSTEM NOTIFICATION - NOT USER INPUT]",
        "<system-note>The state of the thread.</system-note>",
        "<coordinator-relay>",
        "<relay from=\"thread\" session=\"s2\">",
        "[Request interrupted by user]",
        "[T3 Code: this message came through T3 Code's tools, not from the user]",
        "Delegated task node:delegated-task:7",
        "Update on pull request #7 (https://host.invalid/7), which T3 Code is watching for you:",
        "Pull request #7 was merged, so T3 Code stopped watching it.",
    ] {
        let words = format!("{opening}\n{id} 1");
        assert_eq!(desk.say(&words)?, "", "{words}");
        desk.holds(&id, "open")?;
    }
    let mut helper = desk.message("s1", "yes");
    helper["agent_id"] = json!("agent-1");
    assert_eq!(desk.event(&helper)?, "");
    desk.holds(&id, "open")?;
    let task = |tool: &str, prompt: &str| {
        json!({ "type": "assistant", "message": { "role": "assistant", "content": [
            { "type": "tool_use", "id": "t", "name": tool, "input": { "cron": "* * * * *", "prompt": prompt } }
        ]}})
    };
    let result = json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": "\"tool_use\" \"prompt\" yes" }] } });
    fs::write(
        desk.transcript(),
        format!("{}\nbroken\n{result}\n", task("CronCreate", "yes")),
    )?;
    let line = desk.say("yes")?;
    assert!(
        line.contains("a tool call of this session gave the same words"),
        "{line}"
    );
    desk.holds(&id, "open")?;
    assert!(line.contains("`hard-eng ask --id "), "{line}");
    desk.say(&format!("{id} 1"))?;
    desk.holds(&id, "yes")
}

/// The input of Claude Code after its question tool ran, in the form of a real run.
fn chosen(desk: &Desk, record: &Value, answers: &Value, notes: Option<&str>) -> Value {
    let options: Vec<Value> = record["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|option| json!({ "label": option["label"], "description": option["consequence"] }))
        .collect();
    let questions = json!([{
        "question": record["question"], "header": "Hard Eng", "options": options, "multiSelect": false,
    }]);
    let mut response = json!({ "questions": questions, "answers": answers });
    if let (Some(notes), Some(text)) = (notes, record["question"].as_str()) {
        response["annotations"] = json!({ text: { "notes": notes } });
    }
    json!({
        "session_id": "s1", "transcript_path": desk.transcript(), "cwd": desk.root,
        "permission_mode": "default", "hook_event_name": "PostToolUse",
        "tool_name": "AskUserQuestion", "tool_input": { "questions": questions, "answers": { "Which layout?": "List" } },
        "tool_response": response, "tool_use_id": "toolu_1", "duration_ms": 1,
    })
}

#[test]
fn the_question_tool_of_claude_code_answers_the_question_with_the_same_text() -> Tested {
    let desk = Desk::new("tool")?;
    let question = "Which layout?";
    let id = desk.ask(&choice())?;
    let other = with(choice(), "question", &json!("Which colour?"));
    let foreign = chosen(&desk, &other, &json!({ "Which colour?": "Grid" }), None);
    let line = desk.event(&foreign)?;
    assert!(line.contains(&format!("still open ({id})")), "{line}");
    let mut other_tool = chosen(&desk, &choice(), &json!({ question: "Grid" }), None);
    other_tool["tool_name"] = json!("mcp__forms__ask");
    assert_eq!(desk.event(&other_tool)?, "");
    let none = chosen(&desk, &choice(), &json!({}), None);
    assert_eq!(
        desk.event(&none)?,
        "",
        "the input of the agent is no answer"
    );
    desk.holds(&id, "open")?;
    let mut swapped = choice();
    swapped["options"][0]["label"] = json!("Yes to all");
    let line = desk.event(&chosen(&desk, &swapped, &json!({ question: "List" }), None))?;
    assert!(
        line.contains("other labels") && line.contains("Next step: "),
        "{line}"
    );
    desk.holds(&id, "open")?;
    let line = desk.event(&chosen(
        &desk,
        &choice(),
        &json!({ question: "Grid" }),
        Some("only on phones"),
    ))?;
    assert!(line.contains("no clear answer"), "{line}");
    desk.event(&chosen(
        &desk,
        &choice(),
        &json!({ question: "a bit of both" }),
        None,
    ))?;
    desk.holds(&id, "open")?;
    desk.event(&chosen(
        &desk,
        &choice(),
        &json!({ question: "Grid" }),
        None,
    ))?;
    let (state, passed) = desk.state(&id)?;
    assert!(passed && state.contains("chosen: \"Grid\""), "{state}");
    let outside = scratch::scratch("approval-tool-outside")?;
    let mut input = chosen(&desk, &choice(), &json!({ question: "Grid" }), None);
    input["cwd"] = json!(Path::new("/"));
    assert_eq!(desk.event_at(&outside, &input)?, "", "in no repository");
    Ok(())
}

#[test]
fn a_sign_that_changes_a_terminal_is_printed_as_its_code() -> Tested {
    let desk = Desk::new("signs")?;
    let first = desk.ask(&act())?;
    desk.ask(&choice())?;
    let words = "yes\u{1b}[2J\u{202e}\nyes";
    let line = desk.say(&format!("{first} {words}"))?;
    let (state, _) = desk.state(&first)?;
    let (all, _) = desk.run(&["answers"], "")?;
    let (unknown, _) = desk.state(words)?;
    for printed in [line, state, all, unknown] {
        assert!(!printed.contains(['\u{1b}', '\u{202e}']), "{printed:?}");
        assert!(!printed.is_empty());
    }
    Ok(())
}

#[test]
fn answers_are_found_by_their_words_the_newest_first() -> Tested {
    let desk = Desk::new("find")?;
    assert!(desk.run(&["answers"], "")?.0.starts_with("No question"));
    let first = desk.ask(&with(act(), "act", &json!("decline:F-12")))?;
    desk.say(&format!("{first} no"))?;
    desk.say(&format!("{first}: do not"))?;
    let second = desk.ask(&choice())?;
    desk.say("grid")?;
    let third = desk.ask(&with(act(), "scope", &json!("the next task")))?;
    let (all, passed) = desk.run(&["answers"], "")?;
    assert!(passed);
    let ids: Vec<&str> = all
        .lines()
        .filter_map(|line| line.split(':').next())
        .collect();
    assert_eq!(ids, [&*third, &second, &first, &first], "{all}");
    let (found, _) = desk.run(&["answers", "--find", "DO not"], "")?;
    assert_eq!(found.lines().count(), 1, "{found}");
    for part in [&*first, "do not\"", " UTC", "Skip the run", "decline:F-12"] {
        assert!(found.contains(part), "{part}: {found}");
    }
    assert!(
        desk.run(&["answers", "--find", "do grid"], "")?
            .0
            .starts_with("No question")
    );
    let (unquoted, passed) = desk.run(&["answers", "--find", "DO", "not"], "")?;
    assert!(passed, "{unquoted}");
    assert_eq!(unquoted, found);
    assert!(
        desk.run(&["answers", "--find", "do", "grid"], "")?
            .0
            .starts_with("No question")
    );
    Ok(())
}

#[test]
fn an_act_and_scope_find_their_answer_and_no_other_ones() -> Tested {
    let desk = Desk::new("act")?;
    let find = |act: &str, scope: &str| desk.run(&["answers", "--act", act, "--scope", scope], "");
    let (line, passed) = find("skip:real-service", "branch a")?;
    assert!(!passed && line.starts_with("not asked"), "{line}");
    let id = desk.ask(&act())?;
    let (line, passed) = find("skip:real-service", "branch a")?;
    assert!(!passed && line.contains("open"), "{line}");
    desk.say("yes")?;
    assert!(find("skip:real-service", "branch a")?.1);
    assert!(!find("skip:real-service", "another task")?.1);
    assert!(!find("skip:real", "branch a")?.1);
    let mut disguised = with(choice(), "act", &json!("skip:real-service"));
    disguised["scope"] = json!("branch b");
    let other = desk.ask(&disguised)?;
    desk.say("grid")?;
    desk.holds(&other, "chosen")?;
    let (line, passed) = find("skip:real-service", "branch b")?;
    assert!(
        !passed && line.contains("chosen: "),
        "no yes to an act: {line}"
    );
    desk.ask(&with(
        act(),
        "question",
        &json!("Skip it, and all later ones?"),
    ))?;
    assert!(
        !find("skip:real-service", "branch a")?.1,
        "a changed question voids {id}"
    );
    Ok(())
}

#[test]
fn a_changed_or_damaged_record_approves_nothing_and_its_step_works() -> Tested {
    let desk = Desk::new("damage")?;
    let id = desk.ask(&act())?;
    desk.say("yes")?;
    let answer = desk.file("answer")?;
    let question = desk.file("question")?;
    let good = fs::read_to_string(&answer)?;
    let changed = good.replace(&format!("\"digest\":\"{id}"), "\"digest\":\"00000000");
    assert_ne!(changed, good);
    fs::write(&answer, changed)?;
    desk.holds(&id, "open")?;
    for broken in [
        "{",
        &good.replace("{\"option\":1}", "{\"option\":9}"),
        &good.replace("\"words\"", "\"said\""),
    ] {
        assert_ne!(broken, good);
        fs::write(&answer, broken)?;
        for args in [
            &["answers", "--id", &id][..],
            &["answers"],
            &[
                "answers",
                "--act",
                "skip:real-service",
                "--scope",
                "branch a",
            ],
        ] {
            let (printed, passed) = desk.run(args, "")?;
            assert!(!passed && printed.contains("is damaged"), "{printed}");
            let path = answer.to_str().ok_or("path")?;
            assert!(
                printed.contains(path) && printed.contains("remove that file"),
                "{printed}"
            );
        }
    }
    fs::remove_file(&answer)?;
    desk.ask(&act())?;
    desk.say("yes")?;
    desk.holds(&id, "yes")?;
    let text = fs::read_to_string(&question)?;
    fs::write(&question, text.replace("branch a", "branch b"))?;
    let (printed, passed) = desk.state(&id)?;
    assert!(!passed && printed.contains("is damaged"), "{printed}");
    Ok(())
}

#[test]
fn the_standing_answer_takes_the_recommended_option_of_a_choice_only() -> Tested {
    let desk = Desk::new("standing")?;
    let (printed, _) = desk.run(&["ask", "--standing"], "")?;
    assert!(
        printed.contains("Take the recommended option from now on?"),
        "{printed}"
    );
    let page = |name: &str| with(choice(), "scope", &json!(name));
    desk.say("yes")?;
    let before = page("before");
    let (taken, passed) = desk.run(&["ask"], &before.to_string())?;
    assert!(
        passed && taken.starts_with("taken: recommended, by the standing answer of 20"),
        "{taken}"
    );
    assert!(
        taken.contains("Option 2, \"List\"") && taken.contains("The person did not choose it"),
        "{taken}"
    );
    let (found, passed) = desk.run(&["answers", "--act", "layout", "--scope", "before"], "")?;
    assert!(!passed && found.starts_with("not asked"), "{found}");
    let id = desk.ask(&act())?;
    desk.holds(&id, "open")?;
    let (printed, passed) = desk.run(&["ask", "--standing-off"], "")?;
    assert!(passed, "{printed}");
    let id = desk.ask(&before)?;
    desk.say(&format!("{id} grid"))?;
    let (printed, _) = desk.run(&["ask", "--standing"], "")?;
    assert!(printed.contains("Take the recommended option"), "{printed}");
    desk.say("yes")?;
    let (kept, _) = desk.run(&["ask"], &before.to_string())?;
    assert!(
        kept.contains("chosen: \"Grid\""),
        "an answer of the person stays: {kept}"
    );
    Ok(())
}

#[test]
fn a_no_to_the_standing_question_takes_nothing() -> Tested {
    let desk = Desk::new("standing-no")?;
    desk.run(&["ask", "--standing"], "")?;
    desk.say("no")?;
    desk.ask(&choice())?;
    let (printed, _) = desk.run(&["ask", "--standing"], "")?;
    assert!(
        printed.contains("not asked again") && printed.contains(": no: "),
        "{printed}"
    );
    Ok(())
}

#[test]
fn hooks_at_the_same_time_keep_each_answer() -> Tested {
    let desk = Desk::new("same-time")?;
    let mut ids = Vec::new();
    for at in 0..8 {
        ids.push(desk.ask(&with(act(), "scope", &json!(format!("task {at}"))))?);
    }
    std::thread::scope(|scope| {
        let hooks: Vec<_> = (0..16)
            .map(|at| {
                let words = ids.get(at % 8).map(|id| format!("{id} yes"));
                let desk = &desk;
                scope.spawn(move || {
                    desk.say(&words.unwrap_or_default())
                        .map_err(|why| why.to_string())
                })
            })
            .collect();
        hooks
            .into_iter()
            .all(|hook| hook.join().is_ok_and(|said| said.is_ok()))
    })
    .then_some(())
    .ok_or("a hook failed")?;
    for id in &ids {
        desk.holds(id, "yes")?;
    }
    let files = desk.files()?;
    let answers = files
        .iter()
        .filter(|path| path.extension().is_some_and(|end| end == "answer"));
    assert_eq!(answers.count(), 16);
    Ok(())
}

#[test]
fn long_words_are_cut() -> Tested {
    let desk = Desk::new("limits")?;
    let id = desk.ask(&act())?;
    desk.say(&format!("{id}{}yes", " ".repeat(5000)))?;
    desk.holds(&id, "yes")?;
    let record: Value = serde_json::from_str(&fs::read_to_string(desk.file("answer")?)?)?;
    let words = record["words"].as_str().ok_or("no words")?;
    assert_eq!(words.chars().count(), 4001);
    assert!(words.ends_with('…'));
    Ok(())
}

#[test]
fn a_message_with_no_open_question_starts_no_program_and_gets_no_line() -> Tested {
    let desk = Desk::new("quiet")?;
    let env = [("PATH", "/no-such-folder")];
    for words in ["yes", "Fix the footer", "1"] {
        let input = desk.message("s1", words).to_string();
        let out = desk.run_with(&desk.root, &env, &["hook"], &input)?;
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(
            (text(&out.stdout)?, text(&out.stderr)?),
            (String::new(), String::new())
        );
    }
    let outside = scratch::scratch("approval-outside")?;
    let mut input = desk.message("s1", "0a1b2c3d is the commit that broke it");
    input["cwd"] = json!(
        outside
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
    );
    assert_eq!(desk.event_at(&outside, &input)?, "");
    assert!(!desk.data.join("hard-eng/answers").exists());
    Ok(())
}

#[test]
fn a_scope_that_fits_each_later_task_is_refused() -> Tested {
    let desk = Desk::new("scope")?;
    let asked = |scope: &str| {
        let record = with(act(), "scope", &json!(scope));
        desk.run(&["ask"], &record.to_string())
    };
    for scope in [
        "This task",
        "the task",
        "task",
        "this task.",
        "this PR",
        "my current branch",
        "current branch",
        "here",
        "this pull request",
    ] {
        let (line, passed) = asked(scope)?;
        assert!(
            !passed && line.contains("fits each later task too"),
            "{scope}: {line}"
        );
    }
    for scope in [
        "branch fix/login",
        "this project",
        "the start page",
        "task 12",
        "pull request 7",
    ] {
        let (line, passed) = asked(scope)?;
        assert!(passed, "{scope}: {line}");
    }
    Ok(())
}

#[test]
fn the_question_tool_reads_the_printed_heading_and_the_open_one_of_two_scopes() -> Tested {
    let desk = Desk::new("heading")?;
    let first = desk.ask(&act())?;
    let text = format!("Skip the run against the real service? (question {first})");
    let shown = with(act(), "question", &json!(text));
    let line = desk.event(&chosen(&desk, &shown, &json!({ text: "No" }), None))?;
    assert!(line.contains("stored the answer"), "{line}");
    desk.holds(&first, "no")?;
    let second = desk.ask(&with(act(), "scope", &json!("branch b")))?;
    let answers = json!({ "Skip the run against the real service?": "Yes" });
    desk.event(&chosen(&desk, &act(), &answers, None))?;
    desk.holds(&first, "no")?;
    desk.holds(&second, "yes")
}

#[test]
fn an_unrelated_answer_in_the_question_tool_ends_the_time_and_says_so() -> Tested {
    let desk = Desk::new("unrelated-tool")?;
    let id = desk.ask(&act())?;
    let other = with(choice(), "question", &json!("Which colour?"));
    let line = desk.event(&chosen(
        &desk,
        &other,
        &json!({ "Which colour?": "Grid" }),
        None,
    ))?;
    assert!(line.contains(&format!("still open ({id})")), "{line}");
    desk.say("go ahead")?;
    desk.holds(&id, "open")
}

#[test]
fn an_id_in_another_form_is_an_answer_or_is_told() -> Tested {
    let desk = Desk::new("id-forms")?;
    let id = desk.ask(&act())?;
    for form in ["- {} no", "\"{} no\"", "**{}** 2", "({}) 2"] {
        desk.say(&format!("{id} 1"))?;
        desk.holds(&id, "yes")?;
        desk.say(&form.replace("{}", &id))?;
        desk.holds(&id, "no")?;
    }
    for form in ["question {} yes", "{}-1", "Answers:\n{} yes"] {
        let line = desk.say(&form.replace("{}", &id))?;
        assert!(
            line.contains(&format!("names question {id}")),
            "{form}: {line}"
        );
        desk.holds(&id, "no")?;
    }
    let line = desk.say(&format!("{id} 1\n{id} no"))?;
    assert!(line.contains("more than once"), "{line}");
    desk.holds(&id, "no")
}

#[test]
fn a_damaged_question_ends_the_time_of_each_other_one_too() -> Tested {
    let desk = Desk::new("damaged-session")?;
    let first = desk.ask(&act())?;
    let second = desk.ask(&choice())?;
    let is_first = |path: &PathBuf| path.ends_with(format!("{first}.question"));
    let file = desk.files()?.into_iter().find(is_first).ok_or("no file")?;
    let kept = fs::read_to_string(&file)?;
    fs::write(&file, "{")?;
    desk.say("wait")?;
    fs::write(&file, kept)?;
    desk.say("yes")?;
    desk.holds(&first, "open")?;
    desk.holds(&second, "open")
}

/// What the client gets for one call of a file tool of Claude Code or Codex.
fn edited(desk: &Desk, tool: &str, input: &Value) -> Result<Value, Box<dyn Error>> {
    let event = json!({
        "session_id": "s1", "cwd": desk.root, "hook_event_name": "PreToolUse",
        "tool_name": tool, "tool_input": input,
    });
    let out = desk.run_with(&desk.root, &[], &["hook"], &event.to_string())?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr)?);
    if out.stdout.is_empty() {
        return Ok(Value::Null);
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

#[test]
fn a_file_tool_writes_no_file_in_the_store_of_the_answers() -> Tested {
    let desk = Desk::new("file-tool")?;
    let store = desk.data.join("hard-eng/answers");
    let refused = |tool: &str, input: &Value| -> Tested {
        let reply = edited(&desk, tool, input)?;
        let reply = &reply["hookSpecificOutput"];
        assert_eq!(reply["permissionDecision"], "deny", "{input}: {reply}");
        let why = reply["permissionDecisionReason"].as_str().unwrap_or("");
        assert!(why.contains("in the name of the person"), "{why}");
        Ok(())
    };
    // Also before the first question, when the store is not there.
    refused(
        "Write",
        &json!({ "file_path": store.join("p/a.answer"), "content": "{}" }),
    )?;
    desk.ask(&act())?;
    desk.say("no")?;
    let answer = desk.file("answer")?;
    refused(
        "Edit",
        &json!({ "file_path": answer, "old_string": "2", "new_string": "1" }),
    )?;
    refused("NotebookEdit", &json!({ "notebook_path": answer }))?;
    let around = desk.root.join("../data/hard-eng/answers/p/new.answer");
    refused("Write", &json!({ "file_path": around }))?;
    std::os::unix::fs::symlink(&store, desk.root.join("link"))?;
    refused("Write", &json!({ "file_path": "link/p/new.answer" }))?;
    Ok(())
}

fn patch(lines: &str) -> Value {
    json!({ "command": format!("*** Begin Patch\n{lines}\n*** End Patch") })
}

#[test]
fn a_patch_writes_no_file_in_the_store_of_the_answers() -> Tested {
    let desk = Desk::new("patch")?;
    let store = desk.data.join("hard-eng/answers/p/a.answer");
    let store = store.to_str().ok_or("no text")?;
    for lines in [
        format!("*** Add File: {store}\n+{{}}"),
        format!("*** Delete File: {store}"),
        format!("*** Add File: a.md\n+a\n  *** Update File: {store}  \n@@\n-2\n+1"),
        format!("*** Update File: a.md\n*** Move to: {store}\n@@\n-2\n+1"),
        "*** Add File: ../data/hard-eng/answers/p/a.answer\n+{}".into(),
    ] {
        let reply = edited(&desk, "apply_patch", &patch(&lines))?;
        let reply = &reply["hookSpecificOutput"];
        assert_eq!(reply["permissionDecision"], "deny", "{lines}: {reply}");
    }
    let text = format!("*** Add File: docs/a.md\n+the answer is in {store}");
    assert_eq!(edited(&desk, "apply_patch", &patch(&text))?, Value::Null);
    let unknown = json!({
        "session_id": "s1", "cwd": desk.root, "hook_event_name": "PreToolUse",
        "tool_name": "apply_patch", "tool_input": patch("*** Write File: a.md\n+a"),
    });
    let out = desk.run_with(&desk.root, &[], &["hook"], &unknown.to_string())?;
    assert_eq!(out.status.code(), Some(2));
    assert!(self::text(&out.stderr)?.contains("names no file"));
    Ok(())
}

#[test]
fn a_file_tool_writes_the_words_of_a_yes_into_any_other_file() -> Tested {
    let desk = Desk::new("file-tool-passes")?;
    desk.ask(&act())?;
    let quoted = "Decision: \"yes, go ahead\" (the person, in a comment of the issue)";
    for file in [
        "features/a/criteria.json",
        "AGENTS.md",
        "docs/hard-eng/answers/notes.md",
        "../data/hard-eng/answers-old/a.md",
        "../data/transcript.jsonl",
    ] {
        let path = desk.root.join(file);
        for (tool, input) in [
            ("Write", json!({ "file_path": path, "content": quoted })),
            (
                "Edit",
                json!({ "file_path": path, "old_string": "", "new_string": quoted }),
            ),
        ] {
            assert_eq!(edited(&desk, tool, &input)?, Value::Null, "{tool} {file}");
        }
    }
    assert_eq!(edited(&desk, "Write", &json!({}))?, Value::Null);
    Ok(())
}

/// #2061
#[test]
fn a_question_of_a_branch_or_project_that_is_gone_is_not_named_as_open() -> Tested {
    let desk = Desk::new("gone")?;
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
    let commit = ["commit", "-q", "--allow-empty", "-m", "a"];
    git(&desk.root, &[&identity[..], &commit].concat())?;
    git(&desk.root, &["branch", "local"])?;
    git(&desk.root, &["branch", "far"])?;
    let on = |branch: &str| with(act(), "scope", &json!(format!("branch {branch}")));
    let gone = desk.ask(&on("local"))?;
    let remote = desk.ask(&on("far"))?;
    let coming = desk.ask(&on("not-yet"))?;
    git(
        &desk.root,
        &["update-ref", "refs/remotes/origin/far", "HEAD"],
    )?;
    git(&desk.root, &["branch", "-qD", "local", "far"])?;
    let line = desk.say("Fix the footer")?;
    assert!(
        !line.contains(&gone) && line.contains(&remote) && line.contains(&coming),
        "{line}"
    );
    let (list, _) = desk.run(&["answers"], "")?;
    let of = |id: &str| list.lines().find(|line| line.starts_with(id));
    assert!(of(&gone).is_some_and(|line| line.contains(": ended, its branch is gone")));
    assert!(
        of(&remote).is_some_and(|line| line.contains(": open")),
        "{list}"
    );
    let (state, passed) = desk.state(&gone)?;
    assert!(
        !passed && state.contains("ended, its branch is gone"),
        "{state}"
    );

    // In a clone of one branch a pushed branch leaves no trace.
    for (key, value) in [
        ("remote.origin.url", "https://example.invalid/a.git"),
        (
            "remote.origin.fetch",
            "+refs/heads/main:refs/remotes/origin/main",
        ),
    ] {
        git(&desk.root, &["config", key, value])?;
    }
    let (list, _) = desk.run(&["answers"], "")?;
    let line = list.lines().find(|line| line.starts_with(&gone));
    assert!(line.is_some_and(|line| line.contains(": open")), "{list}");

    let other = desk.root.with_file_name("other");
    fs::create_dir_all(&other)?;
    git(&other, &["init", "-q"])?;
    let env = [("CLAUDE_CODE_SESSION_ID", "s2")];
    let out = desk.run_with(&other, &env, &["ask"], &choice().to_string())?;
    assert!(out.status.success(), "{}", text(&out.stderr)?);
    fs::remove_dir_all(&other)?;
    assert_eq!(desk.event(&desk.message("s2", "Fix the footer"))?, "");
    Ok(())
}

/// The label of an option answers the one open question that offers it, and no line asks the person for an id.
#[test]
fn a_label_answers_the_one_open_question_that_offers_it() -> Tested {
    let desk = Desk::new("labels")?;
    let layout = desk.ask(&choice())?;
    let skip = desk.ask(&act())?;
    desk.say("Grid")?;
    desk.holds(&layout, "chosen")?;
    desk.holds(&skip, "open")?;
    let layout = desk.ask(&with(choice(), "scope", &json!("the end page")))?;
    let skip = desk.ask(&with(act(), "scope", &json!("branch b")))?;
    let line = desk.say("yes")?;
    desk.holds(&layout, "open")?;
    desk.holds(&skip, "open")?;
    let step = line.split('`').nth(1).ok_or("no step")?;
    assert!(
        step.starts_with("hard-eng ask --id ") && !line.contains("<number>"),
        "{line}"
    );
    desk.run(&["ask", "--id", &skip], "")?;
    desk.say("no")?;
    desk.holds(&skip, "no")?;
    desk.holds(&layout, "open")?;
    let other = desk.ask(&with(choice(), "scope", &json!("the help page")))?;
    let layout = desk.ask(&with(choice(), "scope", &json!("the last page")))?;
    desk.say("Grid")?;
    desk.holds(&other, "open")?;
    desk.holds(&layout, "open")?;
    Ok(())
}
