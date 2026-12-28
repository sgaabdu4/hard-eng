use super::Tested;
use super::counted::{Cost, Counted};
use super::scratch::scratch;
use super::support::write;
use super::ws::{git, program, text};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const HEAD: &str = "What repeated in this project, in the threads of the last 30 days:\n";
const NONE: &str = "Nothing is recorded for the branch `work`.\n";

struct World {
    root: PathBuf,
    data: PathBuf,
    top: PathBuf,
}

fn world(name: &str) -> Result<World, Box<dyn Error>> {
    let top = scratch(name)?;
    let root = top.join("project");
    write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&root, &["init", "-q", "-b", "work"])?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let data = top.join("data");
    Ok(World { root, data, top })
}

impl World {
    fn thread(&self, name: &str) -> Thread {
        Thread {
            file: self.top.join(format!("{name}.jsonl")),
            root: self.root.clone(),
            data: self.data.clone(),
            calls: 0,
            is_codex: false,
        }
    }

    fn told(&self) -> Result<String, Box<dyn Error>> {
        told(&self.root, &self.data)
    }

    /// Each byte that the program stored.
    fn stored(&self) -> Result<String, Box<dyn Error>> {
        let mut all = String::new();
        for entry in fs::read_dir(self.data.join("hard-eng/look-back"))? {
            all.push_str(&fs::read_to_string(entry?.path())?);
        }
        Ok(all)
    }
}

fn told(root: &Path, data: &Path) -> Result<String, Box<dyn Error>> {
    let out = program()?
        .arg("learn")
        .current_dir(root)
        .env("XDG_DATA_HOME", data)
        .output()?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    Ok(text(&out.stdout))
}

/// The record that a client writes of one thread.
struct Thread {
    file: PathBuf,
    root: PathBuf,
    data: PathBuf,
    calls: usize,
    is_codex: bool,
}

impl Thread {
    fn row(&self, row: &Value) -> Tested {
        let mut file = fs::File::options()
            .create(true)
            .append(true)
            .open(&self.file)?;
        Ok(writeln!(file, "{row}")?)
    }

    fn item(&self, item: &Value) -> Tested {
        let payload = json!({ "type": "item_completed", "thread_id": "t", "item": item });
        self.row(&json!({ "type": "event_msg", "payload": payload }))
    }

    fn call(&mut self, command: &str, answer: &str, code: u8) -> Tested {
        self.calls += 1;
        let thread = self.file.file_stem().unwrap_or_default().display();
        let id = format!("{thread}-{}", self.calls);
        if self.is_codex {
            return self.item(&json!({
                "type": "CommandExecution", "id": id, "command": ["/bin/zsh", "-lc", command],
                "cwd": "/p", "status": "completed", "aggregated_output": answer, "exit_code": code,
            }));
        }
        self.row(&json!({ "type": "assistant", "message": { "content": [
            { "type": "text", "text": "Next." },
            { "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command } },
        ]}}))?;
        let answer = if code == 0 {
            answer.to_owned()
        } else {
            format!("Exit code {code}\n{answer}")
        };
        self.row(&json!({ "type": "user", "message": { "content": [
            { "type": "tool_result", "tool_use_id": id, "is_error": code != 0, "content": answer },
        ]}}))
    }

    fn fails(&mut self, command: &str, error: &str) -> Tested {
        self.call(command, error, 1)
    }

    fn says(&self, words: &str) -> Tested {
        if self.is_codex {
            let content = json!([{ "type": "text", "text": words }]);
            return self.item(&json!({ "type": "UserMessage", "id": "m", "content": content }));
        }
        self.row(&json!({ "type": "user", "message": { "content": words } }))
    }

    fn is_stopped(&mut self) -> Tested {
        self.call("ls", "a", 0)?;
        if self.is_codex {
            return self.row(&json!({ "type": "event_msg", "payload": {
                    "type": "turn_aborted", "reason": "interrupted",
                } }));
        }
        self.row(&json!({ "type": "user", "message": { "content": [
            { "type": "text", "text": "[Request interrupted by user]" },
        ]}}))
    }

    fn input(&self) -> String {
        json!({
            "session_id": self.file,
            "transcript_path": self.file,
            "cwd": self.root,
            "hook_event_name": "Stop",
            "stop_hook_active": false,
        })
        .to_string()
    }

    fn hook(&self) -> Result<Command, Box<dyn Error>> {
        let mut hook = program()?;
        hook.arg("hook")
            .current_dir(&self.root)
            .env("XDG_DATA_HOME", &self.data)
            .env_remove("CLAUDE_PROJECT_DIR");
        Ok(hook)
    }

    fn ends(&self) -> Result<Cost, Box<dyn Error>> {
        let count = Counted::new(self.data.join("watch"))?;
        let cost = count.run(self.hook()?, &self.input())?;
        assert_eq!(cost.code, Some(0), "{}", cost.out);
        Ok(cost)
    }
}

const TEST: &str = "bun test cart";
const FAULT: &str = "error: expected 3 items";

#[test]
fn the_same_command_with_the_same_error_is_named_at_the_third_time() -> Tested {
    for is_codex in [false, true] {
        let world = world(&format!("same-failure-{is_codex}"))?;
        let mut thread = world.thread("one");
        thread.is_codex = is_codex;
        thread.fails(TEST, FAULT)?;
        thread.call("git status", "clean", 0)?;
        thread.fails(TEST, FAULT)?;
        thread.ends()?;
        assert_eq!(world.told()?, NONE);
        thread.fails(TEST, FAULT)?;
        thread.ends()?;
        assert_eq!(
            world.told()?,
            format!("{NONE}{HEAD}- 3 times in one thread: \"{TEST}\" failed with \"{FAULT}\"\n")
        );
    }
    Ok(())
}

#[test]
fn a_test_that_fails_each_time_for_another_reason_is_right_work() -> Tested {
    let world = world("other-failure")?;
    let mut thread = world.thread("one");
    for reason in ["error: no cart", "error: no total", "error: wrong sum"] {
        thread.fails(TEST, reason)?;
    }
    for _ in 0..3 {
        thread.fails("grep a b", "")?;
    }
    thread.call(TEST, "error: a word in a run that passed", 0)?;
    thread.call(TEST, "error: a word in a run that passed", 0)?;
    thread.call(TEST, "error: a word in a run that passed", 0)?;
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn a_copy_of_a_thread_is_not_another_thread() -> Tested {
    let world = world("copies")?;
    let mut thread = world.thread("one");
    thread.fails("gh pr view", "unknown field")?;
    for words in ["No, blue.", "Why red?", "Still red."] {
        thread.says(words)?;
    }
    for name in ["one", "two", "three"] {
        let copy = world.thread(name);
        if name != "one" {
            fs::copy(&thread.file, &copy.file)?;
        }
        copy.says(&format!("Again, not {name}."))?;
        copy.ends()?;
    }
    let told = world.told()?;
    assert!(!told.contains("threads, "), "{told}");
    assert_eq!(
        told.matches("in one thread the person").count(),
        1,
        "{told}"
    );
    Ok(())
}

#[test]
fn a_slip_that_comes_back_in_three_threads_is_named_although_its_numbers_and_paths_differ() -> Tested
{
    let world = world("slip")?;
    for name in ["one", "two"] {
        let mut thread = world.thread(name);
        thread.fails(
            &format!("gh pr view 1{} --json x", name.len()),
            &format!("unknown field in /tmp/{name}/7: x"),
        )?;
        thread.fails("cat a", "cat: a: No such file or directory")?;
        thread.ends()?;
    }
    assert_eq!(world.told()?, NONE);
    let mut thread = world.thread("three");
    thread.fails("gh pr view 9 --json x", "unknown field in /tmp/three/8: x")?;
    thread.ends()?;
    assert_eq!(
        world.told()?,
        format!(
            "{NONE}{HEAD}- in 3 threads, the last time: \"gh pr view 9 --json x\" failed with \"unknown field in /tmp/three/8: x\"\n"
        )
    );
    Ok(())
}

#[test]
fn plain_output_and_a_look_at_what_is_missing_are_no_failure() -> Tested {
    let world = world("no-fault")?;
    let mut thread = world.thread("one");
    for _ in 0..3 {
        for (command, answer) in [
            (
                "grep -n error a.ts; grep b c",
                "12: throw new Error(\"failed\")",
            ),
            ("wc -l a; test -f b", "7"),
            (
                "grep -rn cannot src; false",
                "src/a.ts:3: // cannot be empty",
            ),
            ("git diff --exit-code", "diff --git a/error.ts b/error.ts"),
            ("cat notes.md", "cat: notes.md: No such file or directory"),
            ("kill 7", "kill: (7) - No such process"),
            ("curl site", "curl: (28) error: Connection timed out"),
        ] {
            thread.fails(command, answer)?;
        }
    }
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn a_fault_after_plain_output_is_named() -> Tested {
    for (at, fault) in [
        "fatal: not a git repository",
        "bash: line 1: nope: command not found",
        "error: unknown option `--x`",
        "Usage: tool <file>",
        "Hard Eng: this command is refused",
    ]
    .into_iter()
    .enumerate()
    {
        let world = world(&format!("fault-{at}"))?;
        let mut thread = world.thread("one");
        for _ in 0..3 {
            thread.fails("tool run", &format!("Start\n{fault}\nmore"))?;
        }
        thread.ends()?;
        assert!(world.told()?.contains(&format!("{fault:?}")), "{fault}");
    }
    Ok(())
}

#[test]
fn stops_and_words_against_the_work_are_named_and_new_wishes_are_not() -> Tested {
    for is_codex in [false, true] {
        let world = world(&format!("steering-{is_codex}"))?;
        let mut thread = world.thread("one");
        thread.is_codex = is_codex;
        for wish in [
            "Add a dark mode.",
            "Now a print button.",
            "Notes need a title.",
            "Nothing else for today.",
        ] {
            thread.says(wish)?;
        }
        thread.is_stopped()?;
        thread.says("No, the blue one.")?;
        thread.says("Why is it still red?")?;
        thread.ends()?;
        assert_eq!(world.told()?, NONE);
        thread.says(&format!("No {}", "and a long brief ".repeat(20)))?;
        thread.ends()?;
        assert_eq!(world.told()?, NONE);
        thread.is_stopped()?;
        thread.ends()?;
        assert_eq!(
            world.told()?,
            format!(
                "{NONE}{HEAD}- 3 times in one thread the person stopped the agent or spoke against its work: \"No, the blue one.\", \"Why is it still red?\"\n"
            )
        );
    }
    Ok(())
}

#[test]
fn a_turn_end_reads_only_what_is_new_and_a_record_written_anew_from_its_start() -> Tested {
    let world = world("new-part")?;
    let mut thread = world.thread("one");
    thread.fails(TEST, FAULT)?;
    for _ in 0..4 {
        thread.ends()?;
    }
    assert_eq!(world.told()?, NONE);
    // A row that the client has not finished is read when it is whole.
    thread.fails(TEST, FAULT)?;
    thread.fails(TEST, FAULT)?;
    let whole = fs::read(&thread.file)?;
    fs::write(&thread.file, whole.get(..whole.len() - 9).ok_or("short")?)?;
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    fs::write(&thread.file, &whole)?;
    thread.ends()?;
    assert!(world.told()?.contains("- 3 times in one thread: "));
    fs::remove_file(&thread.file)?;
    thread.fails(TEST, FAULT)?;
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn a_record_that_cannot_be_read_changes_nothing() -> Tested {
    let world = world("unreadable")?;
    let thread = world.thread("one");
    thread.ends()?;
    let without = thread.ends()?.out;
    fs::create_dir(&thread.file)?;
    assert_eq!(thread.ends()?.out, without);
    fs::remove_dir(&thread.file)?;
    assert!(Command::new("mkfifo").arg(&thread.file).status()?.success());
    assert_eq!(thread.ends()?.out, without);
    fs::remove_file(&thread.file)?;
    fs::write(
        &thread.file,
        [b"{\xff\n[]\n{\"type\":7}\n", &[0; 64][..]].concat(),
    )?;
    assert_eq!(thread.ends()?.out, without);
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn nothing_of_a_thread_is_stored_but_counts_and_places() -> Tested {
    let world = world("private")?;
    let mut thread = world.thread("one");
    for _ in 0..3 {
        thread.fails("curl -H SECRET-A https://SECRET-B", "error: SECRET-C")?;
        thread.says("SECRET-D")?;
    }
    thread.ends()?;
    assert!(world.told()?.contains("SECRET-A"));
    let stored = world.stored()?;
    assert!(!stored.contains("SECRET"), "{stored}");
    // The words come from the record, so without it none are left.
    fs::remove_file(&thread.file)?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn a_thread_of_another_project_is_not_named_and_one_of_a_worktree_is() -> Tested {
    let world = world("projects")?;
    let mut thread = world.thread("one");
    for _ in 0..3 {
        thread.fails(TEST, FAULT)?;
    }
    thread.ends()?;
    let other = world.top.join("other");
    write(&other, "a", "")?;
    git(&other, &["init", "-q", "-b", "work"])?;
    git(&other, &["add", "-A"])?;
    git(&other, &["commit", "-q", "-m", "base"])?;
    assert_eq!(told(&other, &world.data)?, NONE);
    git(
        &world.root,
        &["worktree", "add", "-q", "-b", "side", "../side"],
    )?;
    assert!(told(&world.top.join("side"), &world.data)?.contains(HEAD));
    Ok(())
}

#[test]
fn a_long_record_is_read_in_pieces_and_costs_no_git() -> Tested {
    const PIECE: u64 = 32 * 1024 * 1024;
    let world = world("long")?;
    let mut thread = world.thread("one");
    let without = thread.ends()?;
    let long = "a word \"quoted\" ".repeat(4096);
    for _ in 0..620 {
        thread.call("cat log", &long, 0)?;
    }
    assert!(fs::metadata(&thread.file)?.len() > PIECE);
    for _ in 0..3 {
        thread.fails(TEST, FAULT)?;
    }
    let first = thread.ends()?;
    assert_eq!(world.told()?, NONE);
    assert_eq!(first.git.len(), without.git.len());
    // Each run starts to read where the one before it ended.
    let read_up_to = || -> Result<u64, Box<dyn Error>> {
        let seen: Value = serde_json::from_str(&world.stored()?)?;
        Ok(seen["place"].as_u64().ok_or("no place")?)
    };
    let half = read_up_to()?;
    assert!(half > PIECE / 2 && half <= PIECE, "{half}");
    thread.ends()?;
    assert!(world.told()?.contains(HEAD));
    let whole = fs::metadata(&thread.file)?.len();
    assert_eq!(read_up_to()?, whole);
    assert_eq!(thread.ends()?.git.len(), without.git.len());
    assert_eq!(read_up_to()?, whole);
    Ok(())
}

const SLIP: (&str, &str) = ("gh pr view", "unknown field");

/// Threads that made the same slip, one time each.
fn slipped(world: &World, names: &[&str]) -> Tested {
    for name in names {
        let mut thread = world.thread(name);
        thread.fails(SLIP.0, SLIP.1)?;
        thread.ends()?;
    }
    Ok(())
}

#[test]
fn a_thread_that_goes_on_in_another_record_is_still_one() -> Tested {
    let world = world("goes-on")?;
    let mut thread = world.thread("one");
    for name in ["two", "three", "four"] {
        thread.fails(SLIP.0, SLIP.1)?;
        thread.fails(&format!("gh pr view {name}"), SLIP.1)?;
        thread.is_stopped()?;
        let copy = world.thread(name);
        fs::copy(&thread.file, &copy.file)?;
        copy.ends()?;
    }
    let told = world.told()?;
    assert!(!told.contains("threads, "), "{told}");
    assert_eq!(told.matches("- 3 times in one thread").count(), 2, "{told}");
    Ok(())
}

#[test]
fn another_error_with_another_name_is_another_failure_of_one_command() -> Tested {
    let world = world("other-name")?;
    let mut thread = world.thread("one");
    for name in ["tax", "vat", "zip"] {
        thread.fails(TEST, &format!("error: missing \"{name}\""))?;
    }
    for time in ["12ms", "1.4s", "13ms"] {
        thread.fails("tool go", &format!("error: no go [{time}]"))?;
    }
    thread.ends()?;
    let told = world.told()?;
    assert_eq!(told.matches("- 3 times").count(), 1, "{told}");
    assert!(told.contains("\"tool go\""), "{told}");
    Ok(())
}

#[test]
fn a_red_test_in_each_thread_is_no_slip_and_one_missing_column_after_another_is() -> Tested {
    let world = world("red-tests")?;
    for name in ["cart", "login", "mail"] {
        let mut thread = world.thread(name);
        thread.fails(&format!("cargo test {name}"), "error: test failed")?;
        thread.fails("bun run lint:js", "error: 2 faults")?;
        thread.fails("timeout 60 hard-eng check --base x", "error: 2 faults")?;
        thread.fails("psql -c x", &format!("ERROR: column {name} does not exist"))?;
        thread.ends()?;
    }
    let told = world.told()?;
    assert_eq!(told.matches("\n- ").count(), 1, "{told}");
    assert!(
        told.contains("- in 3 threads, the last time: \"psql -c x\""),
        "{told}"
    );
    Ok(())
}

#[test]
fn a_call_that_the_client_cancelled_is_no_failure() -> Tested {
    let world = world("cancelled")?;
    let thread = world.thread("one");
    for at in 0..3 {
        let id = format!("read-{at}");
        thread.row(&json!({ "type": "assistant", "message": { "content": [
            { "type": "tool_use", "id": id, "name": "Read", "input": { "file_path": "a" } },
        ]}}))?;
        thread.row(&json!({ "type": "user", "message": { "content": [
            { "type": "tool_result", "tool_use_id": id, "is_error": true,
              "content": "<tool_use_error>Sibling tool call errored</tool_use_error>" },
        ]}}))?;
    }
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn friendly_words_and_a_bare_answer_are_not_against_the_work() -> Tested {
    let world = world("friendly")?;
    let thread = world.thread("one");
    for words in [
        "No problem, thanks!",
        "Not bad, ship it",
        "Why not use a cache?",
        "Don\u{2019}t worry, looks great",
        "No rush, take your time",
        "No, that's all, thanks!",
        "Not yet, wait for the design",
        "No.",
    ] {
        thread.says(words)?;
    }
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn one_stop_with_an_answer_between_its_rows_counts_once_and_a_replaced_turn_never() -> Tested {
    let world = world("one-stop")?;
    let mut thread = world.thread("one");
    let refused = "The user doesn't want to proceed with this tool use.";
    for at in 0..2 {
        thread.call("ls", "a", 0)?;
        for (id, is_error, content) in [("r", true, refused), ("d", false, "b")] {
            thread.row(&json!({ "type": "user", "message": { "content": [
                { "type": "tool_result", "tool_use_id": format!("{id}{at}"),
                  "is_error": is_error, "content": content },
            ]}}))?;
        }
        thread.row(&json!({ "type": "user", "message": { "content": [
            { "type": "text", "text": "[Request interrupted by user for tool use]" },
        ]}}))?;
    }
    for _ in 0..3 {
        thread.call("ls", "a", 0)?;
        thread.row(&json!({ "type": "event_msg", "payload": {
            "type": "turn_aborted", "reason": "replaced",
        }}))?;
    }
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn an_odd_command_or_id_costs_no_time_and_leaves_no_word() -> Tested {
    let world = world("odd")?;
    let mut thread = world.thread("one");
    let without = thread.ends()?.ticks;
    thread.fails(&format!("{}a", "sudo ".repeat(40_000)), FAULT)?;
    thread.row(&json!({ "type": "assistant", "message": { "content": [
        { "type": "tool_use", "id": "SECRET".repeat(60_000), "name": "Bash",
          "input": { "command": "a;".repeat(200_000) } },
    ]}}))?;
    let cost = thread.ends()?.ticks;
    assert!(cost <= without + 20, "{cost}");
    let stored = world.stored()?;
    assert!(
        !stored.contains("SECRET") && stored.len() < 4096,
        "{}",
        stored.len()
    );
    Ok(())
}

#[test]
fn each_project_gets_only_its_part_of_a_thread() -> Tested {
    let world = world("two-projects")?;
    let other = world.top.join("other");
    write(&other, "AGENTS.md", &hard_eng::install::marked_block())?;
    git(&other, &["init", "-q", "-b", "work"])?;
    git(&other, &["add", "-A"])?;
    git(&other, &["commit", "-q", "-m", "base"])?;
    let mut thread = world.thread("one");
    for _ in 0..2 {
        for root in [&world.root, &other] {
            thread.root.clone_from(root);
            thread.fails(&format!("tool {}", root == &other), FAULT)?;
            thread.fails("tool both", FAULT)?;
            thread.ends()?;
        }
    }
    assert_eq!(world.told()?, NONE);
    assert_eq!(told(&other, &world.data)?, NONE);
    thread.fails("tool true", FAULT)?;
    thread.ends()?;
    assert_eq!(world.told()?, NONE);
    assert!(told(&other, &world.data)?.contains("3 times in one thread: \"tool true\""));
    Ok(())
}

impl Thread {
    /// From here on a turn end has nothing to check, so it is silent.
    fn starts(&self) -> Tested {
        let mut input: Value = serde_json::from_str(&self.input())?;
        input["hook_event_name"] = json!("SessionStart");
        input["source"] = json!("startup");
        Counted::new(self.data.join("watch"))?.run(self.hook()?, &input.to_string())?;
        assert!(self.ends()?.out.contains("saw no change"));
        assert_eq!(self.ends()?.out, "");
        Ok(())
    }
}

/// With one more thread the slip is common enough to be asked for.
const BEFORE: [&str; 4] = ["a1", "a2", "a3", "a4"];
const SAYS: &str =
    "Hard Eng: the work is handed over, and this came back in the threads of this project:";

#[test]
fn a_slip_of_many_threads_is_said_once_after_the_push_of_a_thread_that_made_it() -> Tested {
    let world = world("says")?;
    slipped(&world, &BEFORE)?;
    let mut other = world.thread("other");
    other.starts()?;
    let mut fourth = world.thread("a4");
    fourth.starts()?;
    fourth.call("git push", "done", 0)?;
    assert_eq!(fourth.ends()?.out, "", "four threads are only listed");
    let mut thread = world.thread("three");
    thread.starts()?;
    thread.fails(SLIP.0, SLIP.1)?;
    assert_eq!(
        thread.ends()?.out,
        "",
        "said before the work was handed over"
    );
    other.call("git push -u origin x", "done", 0)?;
    assert_eq!(
        other.ends()?.out,
        "",
        "said to a thread that did not make it"
    );
    thread.fails("git push -u origin x", "error: failed to push")?;
    assert_eq!(thread.ends()?.out, "", "said after a push that failed");
    thread.call("cd a && git push -u origin x", "done", 0)?;
    let said: Value = serde_json::from_str(&thread.ends()?.out)?;
    let reason = said["reason"].as_str().unwrap_or_default();
    assert_eq!(said["decision"], "block");
    assert!(reason.starts_with(SAYS), "{reason}");
    assert!(
        reason.contains(
            ": in 5 threads, in this one: \"gh pr view\" failed with \"unknown field\"\n"
        ),
        "{reason}"
    );
    assert_eq!(thread.ends()?.out, "");
    thread.call("git push", "done", 0)?;
    assert_eq!(thread.ends()?.out, "", "said two times");
    let mut later = world.thread("four");
    later.starts()?;
    later.fails(SLIP.0, SLIP.1)?;
    later.call("git push", "done", 0)?;
    assert!(later.ends()?.out.contains(SAYS), "nobody answered it");
    assert_eq!(later.ends()?.out, "");
    Ok(())
}

/// A thread that makes the slip and hands its work over, with the id of the question.
fn asked(world: &World, name: &str) -> Result<(String, Option<String>), Box<dyn Error>> {
    let mut thread = world.thread(name);
    thread.starts()?;
    thread.fails(SLIP.0, SLIP.1)?;
    thread.call("git push", "done", 0)?;
    let said = thread.ends()?.out;
    let id = said.split("\\n- ").nth(1).and_then(|line| line.get(..8));
    let id = id.map(str::to_owned);
    Ok((said, id))
}

fn answers(world: &World, words: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let out = program()?
        .args(["learn", "--lesson"])
        .args(words)
        .current_dir(&world.root)
        .env("XDG_DATA_HOME", &world.data)
        .output()?;
    Ok((out.status.code(), text(&out.stdout) + &text(&out.stderr)))
}

#[test]
fn a_lesson_that_is_right_work_is_asked_never_again() -> Tested {
    let world = world("lesson-reason")?;
    slipped(&world, &BEFORE)?;
    let (_, id) = asked(&world, "three")?;
    let id = id.ok_or("no id")?;
    assert!(world.told()?.contains(&format!("1 open ({id}).")));
    let (code, said) = answers(&world, &[&id, "--reason", "The server was away."])?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(asked(&world, "four")?.0, "");
    let counted = "Lessons: 1 asked, 0 became a check, 1 needed none, 0 open.";
    assert!(world.told()?.contains(counted), "{}", world.told()?);
    Ok(())
}

#[test]
fn a_thread_is_asked_one_time_and_an_answer_outlives_the_counts() -> Tested {
    let world = world("lesson-once")?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    let mut thread = world.thread("three");
    thread.calls = 9;
    for words in ["No, blue.", "Why red?", "Still red."] {
        thread.says(words)?;
    }
    thread.call("git push", "done", 0)?;
    assert_eq!(thread.ends()?.out, "", "asked two times");
    answers(&world, &[&id, "--reason", "Right work."])?;
    let folder = world.data.join("hard-eng/look-back");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 24 * 60 * 60);
    for entry in fs::read_dir(&folder)? {
        fs::File::options()
            .write(true)
            .open(entry?.path())?
            .set_modified(old)?;
    }
    slipped(&world, &["b1", "b2", "b3", "b4"])?;
    assert_eq!(asked(&world, "five")?.0, "");
    Ok(())
}

#[test]
fn a_check_that_does_not_hold_is_named_to_be_widened_and_text_is_no_check() -> Tested {
    let world = world("lesson-check")?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    write(&world.root, "docs/lesson.md", "Do not.\n")?;
    write(&world.root, "tests/a.test.ts", "\n")?;
    for (words, why) in [
        (
            vec![&*id, "--by", "docs/lesson.md"],
            "text stops no mistake",
        ),
        (
            vec![&*id, "--by", "tests/b.test.ts"],
            "no file of the project",
        ),
        (vec!["00000000", "--by", "tests/a.test.ts"], "open are "),
        (vec![&*id], "usage: "),
        (
            vec![&*id, "--by", "tests/a.test.ts", "--reason", "a"],
            "usage: ",
        ),
    ] {
        let (code, said) = answers(&world, &words)?;
        assert!(code == Some(2) && said.contains(why), "{said}");
    }
    let (code, said) = answers(&world, &[&id, "--by", "tests/a.test.ts"])?;
    assert_eq!(code, Some(0), "{said}");
    let mut old = world.thread("a1");
    old.starts()?;
    old.fails(SLIP.0, SLIP.1)?;
    old.call("git push", "done", 0)?;
    assert_eq!(old.ends()?.out, "", "its work is older than the check");
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    let again = asked(&world, "four")?.0;
    assert!(
        again.contains("(tests/a.test.ts was to stop this and did not, so widen it)"),
        "{again}"
    );
    Ok(())
}

#[test]
fn work_is_handed_over_when_a_remote_holds_it_however_it_got_there() -> Tested {
    let world = world("handed-over")?;
    git(&world.root, &["remote", "add", "origin", "/none"])?;
    let main = "refs/remotes/origin/main";
    git(
        &world.root,
        &["symbolic-ref", "refs/remotes/origin/HEAD", main],
    )?;
    let remote = |commit: &str| git(&world.root, &["update-ref", main, commit]);
    remote("HEAD")?;
    slipped(&world, &BEFORE)?;
    let mut thread = world.thread("three");
    thread.starts()?;
    thread.fails(SLIP.0, SLIP.1)?;
    assert!(!thread.ends()?.out.contains(SAYS), "no work was done yet");
    let tree = git(&world.root, &["rev-parse", "HEAD^{tree}"])?;
    let other = ["commit-tree", &tree, "-p", "HEAD", "-m", "of another"];
    let other = git(&world.root, &other)?;
    remote(&other)?;
    git(&world.root, &["merge", "-q", "--ff-only", &other])?;
    assert!(!thread.ends()?.out.contains(SAYS), "a pull is no work");
    write(&world.root, "docs/a.md", "a\n")?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "docs: a"])?;
    assert!(!thread.ends()?.out.contains(SAYS), "no remote holds it");
    remote("HEAD")?;
    write(&world.root, "docs/a.md", "b\n")?;
    assert!(!thread.ends()?.out.contains(SAYS), "an edit is open");
    git(&world.root, &["checkout", "-q", "--", "docs/a.md"])?;
    let mut said = String::new();
    for _ in 0..2 {
        said += &thread.ends()?.out;
    }
    assert_eq!(said.matches(SAYS).count(), 1, "{said}");
    Ok(())
}

#[test]
fn a_repeat_in_one_thread_is_not_said_and_much_steering_is() -> Tested {
    let world = world("says-steering")?;
    let mut thread = world.thread("one");
    thread.starts()?;
    for _ in 0..5 {
        thread.fails("tool go", FAULT)?;
    }
    thread.call("git push", "done", 0)?;
    assert_eq!(thread.ends()?.out, "");
    for words in ["No, blue.", "Why red?", "Still red."] {
        thread.says(words)?;
    }
    thread.call("git push", "done", 0)?;
    let said = thread.ends()?.out;
    assert!(said.contains(SAYS) && said.contains("Still red."), "{said}");
    Ok(())
}

#[test]
fn only_a_push_that_sends_something_hands_work_over() -> Tested {
    let world = world("no-push")?;
    slipped(&world, &BEFORE)?;
    let mut thread = world.thread("three");
    thread.starts()?;
    thread.fails(SLIP.0, SLIP.1)?;
    let refused = " ! [rejected] x -> x (fetch first)\nerror: failed to push some refs";
    for (command, answer) in [
        ("git stash push", ""),
        ("git push --dry-run", ""),
        ("git push -n origin x", ""),
        ("git commit -m push", ""),
        ("git push --help", ""),
        ("git push origin --delete old", ""),
        ("git push origin x 2>&1 | tail -3", refused),
        ("launcher -q git push --dry-run", ""),
        ("launcher -q git log push", ""),
        ("launcher git push origin --delete old", ""),
    ] {
        thread.call(command, answer, 0)?;
        assert_eq!(thread.ends()?.out, "", "{command}");
    }
    thread.call(
        "launcher -n 19 git -C . push -u origin x >log 2>&1; echo $?",
        "0",
        0,
    )?;
    assert!(thread.ends()?.out.contains(SAYS));
    Ok(())
}

#[test]
fn a_thread_hears_its_own_words_and_none_of_another() -> Tested {
    let world = world("own-words")?;
    for name in BEFORE {
        let mut thread = world.thread(name);
        thread.fails(&format!("curl -H SECRET-{name} https://x"), FAULT)?;
        thread.ends()?;
    }
    let mut thread = world.thread("three");
    thread.starts()?;
    thread.fails("curl -s https://y", FAULT)?;
    thread.call("git push", "done", 0)?;
    let said = thread.ends()?.out;
    assert!(
        said.contains("in 5 threads, in this one") && !said.contains("SECRET"),
        "{said}"
    );
    Ok(())
}

#[test]
fn a_red_run_behind_another_command_is_no_slip() -> Tested {
    let world = world("chains")?;
    let chains = [
        "git add -A && cargo test",
        "npm ci && npm test",
        "source .venv/bin/activate && pytest",
        "set -o pipefail; cargo test 2>&1 | tail",
        "git fetch -q && hard-eng check --base x",
        "bash -c \"hard-eng check\"",
        "npx hard-eng check",
        "cargo nextest run",
        "npx eslint .",
        "make",
    ];
    for name in ["one", "two", "three"] {
        let mut thread = world.thread(name);
        for command in chains {
            thread.fails(command, &format!("error: {command} {name}"))?;
        }
        thread.ends()?;
    }
    assert_eq!(world.told()?, NONE);
    Ok(())
}

#[test]
fn nothing_is_said_while_a_merge_is_open() -> Tested {
    let world = world("merge-open")?;
    slipped(&world, &BEFORE)?;
    let mut thread = world.thread("three");
    thread.starts()?;
    thread.fails(SLIP.0, SLIP.1)?;
    thread.call("git push", "done", 0)?;
    git(&world.root, &["checkout", "-q", "-b", "other"])?;
    write(&world.root, "a.txt", "other\n")?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "other"])?;
    git(&world.root, &["checkout", "-q", "work"])?;
    write(&world.root, "a.txt", "work\n")?;
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "work"])?;
    assert!(git(&world.root, &["merge", "-q", "other"]).is_err());
    assert!(thread.ends()?.out.contains("in the middle of a merge"));
    assert_eq!(thread.ends()?.out, "");
    git(&world.root, &["reset", "-q", "--hard", "HEAD~1"])?;
    assert!(thread.ends()?.out.contains(SAYS));
    Ok(())
}
