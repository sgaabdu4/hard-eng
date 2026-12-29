//! What is asked at the end of a thread, and the answers.

use super::*;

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
pub(super) const BEFORE: [&str; 4] = ["a1", "a2", "a3", "a4"];
const SAYS: &str =
    "Hard Eng: the work is handed over, and this came back in the threads of this project:";
const DAY: u64 = 24 * 60 * 60;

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
    assert_eq!(later.ends()?.out, "", "another thread was just asked");
    a_day_passes(&world)?;
    later.call("git push", "done", 0)?;
    assert!(later.ends()?.out.contains(SAYS), "nobody answered it");
    assert_eq!(later.ends()?.out, "");
    Ok(())
}

/// The last question was put more than a day ago.
fn a_day_passes(world: &World) -> Tested {
    for entry in fs::read_dir(world.data.join("hard-eng/look-back"))? {
        let file = entry?.path();
        if file.extension().is_some_and(|end| end == "lessons") {
            let mut held: Value = serde_json::from_slice(&fs::read(&file)?)?;
            for lesson in held["all"]
                .as_object_mut()
                .ok_or("no lessons")?
                .values_mut()
            {
                lesson["asked_at"] = json!(now()? - DAY - 1);
            }
            fs::write(&file, held.to_string())?;
        }
    }
    Ok(())
}

/// A thread that makes the slip and hands its work over, with the id of the question.
pub(super) fn asked(world: &World, name: &str) -> Result<(String, Option<String>), Box<dyn Error>> {
    asked_at(world, name, now()?, false)
}

fn asked_at(
    world: &World,
    name: &str,
    at: u64,
    is_codex: bool,
) -> Result<(String, Option<String>), Box<dyn Error>> {
    let mut thread = world.thread(name);
    thread.at = Some(at);
    thread.is_codex = is_codex;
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
    let counted = format!(
        "Lessons: 1 asked, 0 became a check, 1 needed none, 0 open.\n- {id} needed none: The server was away.\n"
    );
    assert!(world.told()?.contains(&counted), "{}", world.told()?);
    let (code, said) = answers(&world, &[&id, "--reason", " x "])?;
    assert!(code == Some(2) && said.contains("too little"), "{said}");
    assert!(world.told()?.contains(&counted), "{}", world.told()?);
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

const WAS_THERE: &str = "(tests/a.test.ts was there and did not stop it, so widen it)";

fn commit_all(world: &World, message: &str) -> Tested {
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", message])?;
    Ok(())
}

#[test]
fn only_a_check_that_was_there_before_the_failure_is_named_to_be_widened() -> Tested {
    let world = world("lesson-check")?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    git(&world.root, &["checkout", "-q", "-b", "repair"])?;
    write(&world.root, "tests/a.test.ts", "one\n")?;
    commit_all(&world, "test: a")?;
    let (code, said) = answers(&world, &[&id, "--by", "tests/a.test.ts"])?;
    assert_eq!(code, Some(0), "{said}");
    let answered = now()?;
    let late = asked_at(&world, "late", answered - 5, false)?.0;
    assert_eq!(late, "", "it failed before the answer");
    let mut silent = world.thread("silent");
    silent.starts()?;
    silent.fails(SLIP.0, SLIP.1)?;
    silent.call("git push", "done", 0)?;
    assert_eq!(silent.ends()?.out, "", "nobody knows when it failed");
    git(&world.root, &["checkout", "-q", "work"])?;
    let base = asked_at(&world, "base", answered + 20, false)?.0;
    assert_eq!(base, "", "the check has not landed");
    let count = "Lessons: 1 asked, 1 became a check, 0 needed none, 0 open.";
    assert!(world.told()?.contains(count), "{}", world.told()?);
    git(&world.root, &["merge", "-q", "--ff-only", "repair"])?;
    let early = asked_at(&world, "early", answered - 5, true)?.0;
    assert_eq!(early, "", "it failed before the check landed");
    let again = asked_at(&world, "four", answered + 20, true)?.0;
    assert!(again.contains(WAS_THERE), "{again}");
    let count = format!("Lessons: 1 asked, 0 became a check, 0 needed none, 1 open ({id}).");
    assert!(world.told()?.contains(&count), "{}", world.told()?);
    git(&world.root, &["checkout", "-q", "HEAD~1"])?;
    let old = asked_at(&world, "old", now()? + 20, false)?.0;
    assert_eq!(old, "", "another thread was just asked to widen it");
    Ok(())
}

#[test]
fn a_check_that_got_more_after_the_answer_and_a_rule_are_named_too() -> Tested {
    let world = world("lesson-more")?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    write(&world.root, "tests/a.test.ts", "one\n")?;
    answers(&world, &[&id, "--by", "tests/a.test.ts"])?;
    write(&world.root, "tests/a.test.ts", "one\ntwo\n")?;
    commit_all(&world, "test: a")?;
    let more = asked_at(&world, "four", now()? + 20, false)?.0;
    assert_eq!(more, "", "nobody can say if its new part is there");
    let more = asked_at(&world, "week", now()? + 8 * DAY, false)?.0;
    assert!(more.contains(WAS_THERE), "{more}");
    let (code, said) = answers(&world, &[&id, "--by", "ai-sdk-retries"])?;
    assert_eq!(code, Some(0), "{said}");
    assert_eq!(asked_at(&world, "five", now()? - 5, false)?.0, "");
    let rule = asked_at(&world, "six", now()? + 20, false)?.0;
    assert!(rule.contains("(ai-sdk-retries was there and"), "{rule}");
    Ok(())
}

#[test]
fn a_check_that_is_not_there_after_a_week_is_asked_for() -> Tested {
    const NOT_THERE: &str = "(a.test.ts was not there, so land it or give another answer)";
    let world = world("lesson-gone")?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    write(&world.root, ".gitignore", "out/\n")?;
    write(&world.root, "out/a.test.ts", "one\n")?;
    write(&world.root, "b.test.ts", " \n")?;
    for (file, why) in [("out/a.test.ts", "is ignored"), ("b.test.ts", "is empty")] {
        let (code, said) = answers(&world, &[&id, "--by", file])?;
        assert!(code == Some(2) && said.contains(why), "{said}");
    }
    write(&world.root, "a.test.ts", "one\n")?;
    let (code, said) = answers(&world, &[&id, "--by", "a.test.ts"])?;
    assert_eq!(code, Some(0), "{said}");
    fs::remove_file(world.root.join("a.test.ts"))?;
    let soon = asked_at(&world, "soon", now()? + 6 * DAY, false)?.0;
    assert_eq!(soon, "", "it can still land");
    let late = asked_at(&world, "late", now()? + 8 * DAY, false)?.0;
    assert!(late.contains(NOT_THERE), "{late}");
    Ok(())
}

#[test]
fn a_check_is_found_from_each_project_folder_of_the_repository() -> Tested {
    let world = world("lesson-folders")?;
    let part = World {
        root: world.root.join("part"),
        data: world.data.clone(),
        top: world.top.clone(),
    };
    write(&part.root, "AGENTS.md", &hard_eng::install::marked_block())?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    write(&part.root, "tests/a.test.ts", "one\n")?;
    commit_all(&world, "test: a")?;
    let inner = World {
        root: part.root.join("tests"),
        data: world.data.clone(),
        top: world.top.clone(),
    };
    let (code, said) = answers(&inner, &[&id, "--by", "a.test.ts"])?;
    assert!(
        code == Some(2) && said.contains("from the project folder"),
        "{said}"
    );
    let (code, said) = answers(&inner, &[&id, "--by", "tests/a.test.ts"])?;
    assert_eq!(code, Some(0), "{said}");
    let other = asked_at(&world, "four", now()? + 20, false)?.0;
    let named = "(part/tests/a.test.ts was there and did not stop it";
    assert!(other.contains(named), "{other}");
    let (code, said) = answers(&inner, &[&id, "--by", "tests/a.test.ts"])?;
    assert_eq!(code, Some(0), "{said}");
    let own = asked_at(&part, "five", now()? + 20, false)?.0;
    assert!(own.contains(named), "{own}");
    Ok(())
}

#[test]
fn the_answers_of_a_newer_version_are_not_written_over() -> Tested {
    let world = world("lesson-newer")?;
    slipped(&world, &BEFORE)?;
    asked(&world, "three")?.1.ok_or("no id")?;
    let folder = world.data.join("hard-eng/look-back");
    let file = fs::read_dir(folder)?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .find(|file| file.extension().is_some_and(|end| end == "lessons"))
        .ok_or("no lessons")?;
    let newer = r#"{"format":2,"all":{}}"#;
    fs::write(&file, newer)?;
    assert_eq!(asked(&world, "four")?.0, "");
    assert_eq!(fs::read_to_string(&file)?, newer);
    Ok(())
}

#[test]
fn an_older_check_whose_widening_has_not_landed_is_not_named() -> Tested {
    let world = world("lesson-widened")?;
    write(&world.root, "tests/a.test.ts", "one\n")?;
    git(&world.root, &["add", "-A"])?;
    let early = ["-c", "user.name=a", "-c", "user.email=a@b.c"];
    let date = format!("--date=@{}", now()? - 900);
    let commit = ["commit", "-q", "-m", "test: a", &date];
    git(&world.root, &[&early[..], &commit[..]].concat())?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    git(&world.root, &["checkout", "-q", "-b", "repair"])?;
    write(&world.root, "tests/a.test.ts", "one\ntwo\n")?;
    commit_all(&world, "test: more")?;
    answers(&world, &[&id, "--by", "tests/a.test.ts"])?;
    git(&world.root, &["checkout", "-q", "work"])?;
    assert_eq!(asked_at(&world, "base", now()? + 20, false)?.0, "");
    git(&world.root, &["merge", "-q", "--ff-only", "repair"])?;
    let landed = asked_at(&world, "four", now()? + 20, false)?.0;
    assert!(landed.contains(WAS_THERE), "{landed}");
    Ok(())
}

#[test]
fn text_is_no_check_and_a_file_that_a_program_obeys_is_one() -> Tested {
    let world = world("lesson-text")?;
    slipped(&world, &BEFORE)?;
    let id = asked(&world, "three")?.1.ok_or("no id")?;
    let texts = [
        "docs/lesson.md",
        "README",
        "notes.rst",
        "X.MD",
        ".cursorrules",
        "a/NOTES.Txt",
        "AGENTS",
    ];
    for file in texts {
        write(&world.root, file, "Do not.\n")?;
        let (code, said) = answers(&world, &[&id, "--by", file])?;
        let is_refused = code == Some(2) && said.contains("text stops no mistake");
        assert!(is_refused, "{file}: {said}");
    }
    for (words, why) in [
        (
            vec![&*id, "--by", "tests/b.test.ts"],
            "no file of the project",
        ),
        (vec!["00000000", "--by", "Makefile"], "open are "),
        (vec![&*id], "usage: "),
        (vec![&*id, "--by", "Makefile", "--reason", "a"], "usage: "),
    ] {
        write(&world.root, "Makefile", "all:\n")?;
        let (code, said) = answers(&world, &words)?;
        assert!(code == Some(2) && said.contains(why), "{said}");
    }
    let hook = world.root.join(".githooks/pre-push");
    write(&world.root, ".githooks/pre-push", "#!/bin/sh\n")?;
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))?;
    for file in [
        "Makefile",
        ".npmrc",
        ".gitignore",
        ".githooks/pre-push",
        "a.toml",
        "b.test.ts",
    ] {
        if !world.root.join(file).exists() {
            write(&world.root, file, "a\n")?;
        }
        let (code, said) = answers(&world, &[&id, "--by", file])?;
        assert_eq!(code, Some(0), "{file}: {said}");
    }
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
fn work_that_was_merged_is_handed_over_also_when_its_branch_is_gone() -> Tested {
    let world = world("handed-over-merged")?;
    git(&world.root, &["remote", "add", "origin", "/none"])?;
    let main = "refs/remotes/origin/main";
    // Files that go need no scan for secrets, whose rules this machine may not have.
    for file in ["a.txt", "b.txt", "of-another.txt"] {
        write(&world.root, file, "old\n")?;
    }
    git(&world.root, &["add", "-A"])?;
    git(&world.root, &["commit", "-q", "-m", "feat: old files"])?;
    git(
        &world.root,
        &["symbolic-ref", "refs/remotes/origin/HEAD", main],
    )?;
    git(&world.root, &["update-ref", main, "HEAD"])?;
    slipped(&world, &BEFORE)?;
    let mut thread = world.thread("three");
    thread.starts()?;
    thread.fails(SLIP.0, SLIP.1)?;
    git(&world.root, &["switch", "-q", "-c", "piece"])?;
    for file in ["a.txt", "b.txt"] {
        git(&world.root, &["rm", "-q", file])?;
        git(&world.root, &["commit", "-q", "-m", "feat: less"])?;
    }
    // The host joined another request first, and no remote branch holds a commit of this one.
    let landed = |file: &str| -> Tested {
        git(&world.root, &["checkout", "-q", "--detach", main])?;
        git(&world.root, &["rm", "-q", file])?;
        git(&world.root, &["commit", "-q", "-m", "landed"])?;
        git(&world.root, &["update-ref", main, "HEAD"])?;
        git(&world.root, &["switch", "-q", "piece"])?;
        Ok(())
    };
    landed("of-another.txt")?;
    landed("a.txt")?;
    assert!(!thread.ends()?.out.contains(SAYS), "a half is not all");
    landed("b.txt")?;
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
        ("echo git push", ""),
        ("man git push", ""),
        ("ls git push", ""),
        ("launcher -q git push --dry-run", ""),
    ] {
        thread.call(command, answer, 0)?;
        assert_eq!(thread.ends()?.out, "", "{command}");
    }
    for (name, command, answer) in [
        ("three", "git push origin x 2>&1 | tail -3", "x -> x"),
        (
            "four",
            "nohup git -C . push -u origin x >log 2>&1; echo $?",
            "0",
        ),
    ] {
        let mut thread = world.thread(name);
        thread.calls = 90;
        if name != "three" {
            thread.starts()?;
        }
        thread.fails(SLIP.0, SLIP.1)?;
        thread.call(command, answer, 0)?;
        assert!(thread.ends()?.out.contains(SAYS), "{command}");
        a_day_passes(&world)?;
    }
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
