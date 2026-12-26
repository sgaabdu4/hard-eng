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

const HEAD: &str = "What repeated in the threads of this project in the last 30 days:\n";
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
            return self
                .row(&json!({ "type": "event_msg", "payload": { "type": "turn_aborted" } }));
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
    assert!(!told.contains("threads: "), "{told}");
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
            "{NONE}{HEAD}- in 3 threads: \"gh pr view 9 --json x\" failed with \"unknown field in /tmp/three/8: x\"\n"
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
    assert!(first.ticks <= without.ticks + 60, "{}", first.ticks);
    thread.ends()?;
    assert!(world.told()?.contains(HEAD));
    let last = thread.ends()?;
    assert!(last.ticks <= without.ticks + 3, "{}", last.ticks);
    Ok(())
}
