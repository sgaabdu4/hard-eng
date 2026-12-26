use super::*;

const MAIN: &str = "lib/main.dart";

/// A Dart app whose analyzer reports what a file outside the project says.
struct App {
    root: PathBuf,
    data: PathBuf,
    path: PathBuf,
    edits: std::cell::Cell<usize>,
}

/// One finding of the report: the file, the line and the rule.
type Found<'a> = (&'a str, u32, &'a str);

const ONE: &[Found<'static>] = &[(MAIN, 1, "unused_import")];

fn app(name: &str) -> Result<App, Box<dyn Error>> {
    let script = "#!/bin/sh\nreport=\"${0%/sdk/bin/dart}/report.json\"\ncat \"$report\"\ngrep -q '\"code\"' \"$report\" && exit 2\nexit 0\n";
    let (root, data, path) = dart(name, script)?;
    let edits = std::cell::Cell::new(0);
    let app = App {
        root,
        data,
        path,
        edits,
    };
    app.report(ONE)?;
    Ok(app)
}

impl App {
    fn session(&self, client: Client) -> Session {
        let mut session = Session::new(client, &self.root, &self.data);
        session.env = vec![("PATH", self.path.clone())];
        session
    }

    fn report(&self, found: &[Found]) -> Tested {
        let diagnostics: Vec<Value> = found
            .iter()
            .map(|(file, line, code)| {
                let at = json!({ "offset": 0, "line": line, "column": 7 });
                json!({
                    "code": code, "severity": "WARNING", "type": "STATIC_WARNING",
                    "location": { "file": file, "range": { "start": at, "end": at } },
                    "problemMessage": format!("PRIVATE-MESSAGE about {code}"),
                })
            })
            .collect();
        let report = json!({ "version": 1, "diagnostics": diagnostics });
        write(&self.root, "../report.json", &report.to_string())
    }

    fn edit(&self) -> Tested {
        self.edits.set(self.edits.get() + 1);
        let line = format!("void main() {{ }}\n// edit {}\n", self.edits.get());
        write(&self.root, MAIN, &line)
    }

    /// An edit, and then the reason of the block of the next turn end.
    fn fails(&self, session: &Session) -> Result<String, Box<dyn Error>> {
        self.edit()?;
        session.blocked()
    }

    fn learn(&self, words: &[&str]) -> Result<Learned, Box<dyn Error>> {
        learn(&self.root, &self.data, &self.path, words)
    }
}

struct Learned {
    code: Option<i32>,
    out: String,
    err: String,
}

fn learn(root: &Path, data: &Path, path: &Path, words: &[&str]) -> Result<Learned, Box<dyn Error>> {
    let out = program()?
        .arg("learn")
        .args(words)
        .current_dir(root)
        .env("XDG_DATA_HOME", data)
        .env("PATH", path)
        .output()?;
    Ok(Learned {
        code: out.status.code(),
        out: text(&out.stdout),
        err: text(&out.stderr),
    })
}

fn asks(rule: &str, file: &str) -> String {
    format!(
        "The same failure again after an edit: {rule} in \"{file}\". Both fixes shared an assumption. Name it, test it, then run: hard-eng learn --cause "
    )
}

fn asks_again(times: u32, rule: &str, file: &str) -> String {
    format!(
        "The same failure {times} times now after edits: {rule} in \"{file}\". The fixes shared an assumption. Name it, test it, then run: hard-eng learn --cause "
    )
}

const WORDS: &str = " --assumed <text> --seen <text> --result <text>";

fn is_silent(reason: &str) -> bool {
    !reason.contains("The same failure") && !reason.contains("hard-eng learn")
}

/// The id in an asking line, which has to be 8 hex digits.
fn id_of(line: &str) -> Result<String, Box<dyn Error>> {
    let (_, rest) = line.split_once("learn --cause ").ok_or(line)?;
    let id = rest.strip_suffix(WORDS).ok_or(line)?;
    assert!(
        id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit()),
        "{line}"
    );
    Ok(id.to_owned())
}

/// The last line of a second failure: it asks, and all before it is as at a first one.
fn last_asks<'a>(reason: &'a str, rule: &str, file: &str) -> Result<&'a str, Box<dyn Error>> {
    let (before, line) = reason.rsplit_once('\n').ok_or(reason)?;
    assert!(line.starts_with(&asks(rule, file)), "{reason}");
    assert!(line.ends_with(WORDS), "{reason}");
    assert!(is_silent(before), "{reason}");
    Ok(line)
}

/// The id of the cause after a second failure of the one finding of `ONE`.
fn second(app: &App, session: &Session) -> Result<String, Box<dyn Error>> {
    assert!(is_silent(&app.fails(session)?));
    let reason = app.fails(session)?;
    id_of(last_asks(&reason, "unused_import", MAIN)?)
}

fn files(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path, ending));
        } else if path.extension().is_some_and(|end| end == ending) {
            found.push(path);
        }
    }
    found
}

fn record(data: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let found = files(&data.join("hard-eng/learn"), "json");
    assert_eq!(found.len(), 1, "{found:?}");
    Ok(found.first().ok_or("no record")?.clone())
}

fn age(path: &Path, days: u64) -> Tested {
    let at = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
    fs::File::options()
        .write(true)
        .open(path)?
        .set_modified(at)?;
    Ok(())
}

#[test]
fn the_second_failure_of_a_cause_asks_for_the_shared_assumption_and_the_third_says_it_first()
-> Tested {
    for client in CLIENTS {
        let app = app(&format!("learn-second-{client:?}"))?;
        let session = app.session(client);
        app.edit()?;
        let first = session.blocked()?;
        let base = git(&app.root, &["rev-parse", "HEAD"])?;
        let check = program()?
            .args(["check", "--base", &base, "--root"])
            .arg(&app.root)
            .env("XDG_DATA_HOME", &app.data)
            .env("PATH", &app.path)
            .output()?;
        let findings = |all: &str| all.rsplit_once('\n').map(|(lines, _)| lines.to_owned());
        assert_eq!(
            findings(text(&check.stderr).replacen(BY_HAND, "", 1).trim_end()),
            findings(&first),
            "as today"
        );

        let second = app.fails(&session)?;
        let line = last_asks(&second, "unused_import", MAIN)?;
        let id = id_of(line)?;

        let third = app.fails(&session)?;
        let (line, rest) = third.split_once('\n').ok_or("one line")?;
        assert!(
            line.starts_with(&asks_again(3, "unused_import", MAIN)),
            "{third}"
        );
        assert_eq!(id_of(line)?, id);
        assert!(is_silent(rest), "{third}");
        assert!(rest.starts_with("lib/main.dart:1 unused_import"), "{third}");

        let fourth = app.fails(&session)?;
        assert!(
            fourth.starts_with(&asks_again(4, "unused_import", MAIN)),
            "{fourth}"
        );
        assert!(session.told()?.contains("still fails"), "the same state");
    }
    Ok(())
}

#[test]
fn a_finding_that_moved_and_another_session_of_the_branch_still_count() -> Tested {
    let app = app("learn-moved")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    app.report(&[(MAIN, 11, "unused_import")])?;
    let moved = app.fails(&session)?;
    assert!(moved.contains("lib/main.dart:11 unused_import"), "{moved}");
    last_asks(&moved, "unused_import", MAIN)?;

    let mut other = app.session(Client::Codex);
    other.id = "another session".into();
    other.start("startup")?;
    let third = app.fails(&other)?;
    assert!(
        third.starts_with(&asks_again(3, "unused_import", MAIN)),
        "{third}"
    );
    Ok(())
}

#[test]
fn a_file_of_the_report_is_named_from_the_project() -> Tested {
    let app = app("learn-absolute")?;
    let session = app.session(Client::Codex);
    let file = format!("{}/{MAIN}", hard_eng::git::shown(&app.root.canonicalize()?));
    app.report(&[(&file, 1, "unused_import")])?;
    assert!(is_silent(&app.fails(&session)?));
    let second = app.fails(&session)?;
    let line = second.lines().next_back().unwrap_or_default();
    assert!(line.starts_with(&asks("unused_import", MAIN)), "{second}");
    Ok(())
}

#[test]
fn the_same_files_are_no_second_sighting() -> Tested {
    let app = app("learn-same-tree")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    assert!(session.told()?.contains("still fails"));
    for id in ["second", "third"] {
        let mut other = app.session(Client::Codex);
        other.id = id.into();
        assert!(is_silent(&other.blocked()?), "{id}");
    }
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    let mut late = app.session(Client::Codex);
    late.id = "late".into();
    assert!(is_silent(&late.blocked()?), "these files were counted");
    Ok(())
}

#[test]
fn another_rule_or_another_file_is_no_second_sighting() -> Tested {
    let app = app("learn-other")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    app.report(&[(MAIN, 1, "dead_code")])?;
    assert!(is_silent(&app.fails(&session)?), "another rule");
    app.report(&[("lib/other.dart", 1, "unused_import")])?;
    assert!(is_silent(&app.fails(&session)?), "another file");
    app.report(&[(MAIN, 1, "dead_code")])?;
    last_asks(&app.fails(&session)?, "dead_code", MAIN)?;
    Ok(())
}

#[test]
fn fewer_findings_of_a_cause_are_progress_and_no_sighting() -> Tested {
    let app = app("learn-progress")?;
    let session = app.session(Client::Claude);
    let three: &[Found] = &[
        (MAIN, 1, "unused_import"),
        (MAIN, 2, "unused_import"),
        (MAIN, 3, "unused_import"),
    ];
    app.report(three)?;
    assert!(is_silent(&app.fails(&session)?));
    app.report(&three[..2])?;
    assert!(is_silent(&app.fails(&session)?), "from 3 to 2");
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    app.report(ONE)?;
    assert!(is_silent(&app.fails(&session)?), "from 2 to 1");
    Ok(())
}

#[test]
fn another_branch_counts_for_itself_and_a_detached_head_stores_nothing() -> Tested {
    let app = app("learn-branches")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    git(&app.root, &["switch", "-q", "-c", "other"])?;
    assert!(is_silent(&app.fails(&session)?), "another branch");
    git(&app.root, &["switch", "-q", "--detach"])?;
    for _ in 0..3 {
        assert!(is_silent(&app.fails(&session)?), "a detached head");
    }
    let told = app.learn(&[])?;
    assert_eq!(told.code, Some(0), "{}", told.err);
    assert!(told.out.contains("detached"), "{}", told.out);
    git(&app.root, &["switch", "-q", "work"])?;
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    assert_eq!(files(&app.data.join("hard-eng/learn"), "json").len(), 2);
    Ok(())
}

#[test]
fn a_pass_starts_the_count_again_and_keeps_the_record() -> Tested {
    let app = app("learn-pass")?;
    let session = app.session(Client::Claude);
    second(&app, &session)?;
    app.report(&[])?;
    app.edit()?;
    let passed = session.told()?;
    assert!(
        passed
            .starts_with("hard-eng check passes. Still owed: dart-dead-code, dart-lines-covered."),
        "{passed}"
    );
    let told = app.learn(&[])?;
    assert!(
        told.out.contains("2 sightings, 0 since the last pass"),
        "{}",
        told.out
    );
    app.report(ONE)?;
    assert!(is_silent(&app.fails(&session)?), "after a pass");
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    Ok(())
}

#[test]
fn a_smaller_count_after_a_pass_is_no_progress() -> Tested {
    let app = app("learn-pass-count")?;
    let session = app.session(Client::Claude);
    let two: &[Found] = &[(MAIN, 1, "unused_import"), (MAIN, 2, "unused_import")];
    app.report(two)?;
    assert!(is_silent(&app.fails(&session)?));
    app.report(&[])?;
    app.edit()?;
    session.told()?;
    app.report(ONE)?;
    assert!(is_silent(&app.fails(&session)?), "after a pass");
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    Ok(())
}

#[test]
fn a_stopped_run_a_bad_report_and_a_helper_at_work_count_nothing() -> Tested {
    let app = app("learn-stopped")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    write(&app.root, "tools.lock.json", "{")?;
    for _ in 0..2 {
        let reason = app.fails(&session)?;
        assert!(
            reason.starts_with("dart-analyze, dart-format: not run, "),
            "{reason}"
        );
        assert!(is_silent(&reason), "{reason}");
    }
    fs::remove_file(app.root.join("tools.lock.json"))?;
    write(&app.root, "../report.json", "{\"version\": 9, \"code\": 1}")?;
    for _ in 0..2 {
        let reason = app.fails(&session)?;
        assert!(reason.contains("cannot be trusted"), "{reason}");
        assert!(is_silent(&reason), "{reason}");
    }
    app.report(ONE)?;
    for _ in 0..2 {
        app.edit()?;
        let mut input = session.stop(false);
        input["background_tasks"] = json!([{ "type": "subagent" }]);
        let told = session.reply(&input)?;
        assert_eq!(told["decision"], Value::Null, "{told}");
        assert!(is_silent(&told.to_string()), "{told}");
    }
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    Ok(())
}

#[test]
fn more_causes_at_once_name_the_most_seen_one_and_count_the_others() -> Tested {
    let app = app("learn-more")?;
    let session = app.session(Client::Claude);
    let all: &[Found] = &[
        (MAIN, 1, "unused_import"),
        ("lib/b.dart", 2, "dead_code"),
        ("lib/c.dart", 3, "unused_local"),
    ];
    app.report(&all[2..])?;
    assert!(is_silent(&app.fails(&session)?));
    app.report(all)?;
    let second = app.fails(&session)?;
    last_asks(&second, "unused_local", "lib/c.dart")?;
    let third = app.fails(&session)?;
    let line = third.lines().next().unwrap_or_default();
    assert!(
        line.starts_with(
            &asks_again(3, "unused_local", "lib/c.dart").replace(". The", " and 2 more. The")
        ),
        "{third}"
    );
    Ok(())
}

#[test]
fn antigravity_is_asked_in_its_own_form() -> Tested {
    let app = app("learn-antigravity")?;
    let session = app.session(Client::Codex);
    let stop = || -> Result<String, Box<dyn Error>> {
        app.edit()?;
        let all = json!({ "terminationReason": "NO_TOOL_CALL", "executionNum": 0 });
        let reply = session.reply(&antigravity("Stop", &app.root, &all))?;
        assert_eq!(reply["decision"], "continue", "{reply}");
        let reason = reply["reason"].as_str().unwrap_or_default();
        Ok(reason.strip_suffix(WHOLE_ANSWER).ok_or(reason)?.to_owned())
    };
    assert!(is_silent(&stop()?));
    last_asks(&stop()?, "unused_import", MAIN)?;
    Ok(())
}

const WHY: [&str; 6] = [
    "--assumed",
    "the import is used by the tests",
    "--seen",
    "a search of the tests finds no use",
    "--result",
    "the assumption was wrong",
];

fn answer(app: &App, id: &str, words: &[&str]) -> Result<Learned, Box<dyn Error>> {
    app.learn(&[&["--cause", id], words].concat())
}

#[test]
fn an_answer_ends_the_ask_and_two_more_failures_bring_it_back() -> Tested {
    let app = app("learn-answer")?;
    let session = app.session(Client::Claude);
    let id = second(&app, &session)?;
    let open = app.learn(&[])?;
    assert_eq!(open.code, Some(1), "{}{}", open.out, open.err);
    assert!(open.out.contains(&id), "{}", open.out);
    assert!(open.out.contains("no answer"), "{}", open.out);

    let stored = answer(&app, &id, &WHY)?;
    assert_eq!(stored.code, Some(0), "{}", stored.err);
    let told = app.learn(&[])?;
    assert_eq!(told.code, Some(0), "{}{}", told.out, told.err);
    for part in [
        "unused_import in lib/main.dart",
        "2 sightings",
        "assumed \"the import is used by the tests\"",
        "seen \"a search of the tests finds no use\"",
        "result \"the assumption was wrong\"",
    ] {
        assert!(told.out.contains(part), "{part}\n{}", told.out);
    }

    assert!(
        is_silent(&app.fails(&session)?),
        "one failure after the answer"
    );
    let back = app.fails(&session)?;
    let line = back.lines().next().unwrap_or_default();
    assert!(
        line.starts_with("The same failure 4 times now after edits: unused_import in \"lib/main.dart\". The answer given before was not enough (assumed \"the import is used by the tests\"). Name another assumption, test it, then run: hard-eng learn --cause "),
        "{back}"
    );
    assert_eq!(id_of(line)?, id);
    Ok(())
}

#[test]
fn a_wrong_id_equal_texts_a_control_character_and_a_long_text_are_refused() -> Tested {
    let app = app("learn-refused")?;
    let session = app.session(Client::Codex);
    let none = answer(&app, "00000000", &WHY)?;
    assert_eq!(none.code, Some(2), "{}", none.out);
    let id = second(&app, &session)?;
    let long = "x".repeat(301);
    let just = "é".repeat(300);
    for (at, word, why) in [
        (1, "", "1 to 300"),
        (1, "  ", "1 to 300"),
        (3, long.as_str(), "1 to 300"),
        (5, "one\ntwo", "one line"),
        (5, "one\u{2028}two", "one line"),
        (1, "a\u{7}b", "one line"),
        (3, "the import is used by the tests", "differ"),
        (5, "a search of the tests finds no use", "differ"),
    ] {
        let mut words = WHY;
        words[at] = word;
        let refused = answer(&app, &id, &words)?;
        assert_eq!(refused.code, Some(2), "{word:?} {}", refused.out);
        assert!(refused.err.contains(why), "{word:?} {}", refused.err);
        assert!(refused.err.contains("Next step: "), "{}", refused.err);
    }
    let unknown = answer(&app, "00000000", &WHY)?;
    assert_eq!(unknown.code, Some(2));
    assert!(
        unknown
            .err
            .contains(&format!("{id} (unused_import in lib/main.dart)")),
        "{}",
        unknown.err
    );
    for words in [
        &["--cause", id.as_str()][..],
        &["--cause", &id, "--assumed", "a", "--seen", "b"],
        &["--assumed", "a"],
        &["--other"],
    ] {
        let wrong = app.learn(words)?;
        assert_eq!(wrong.code, Some(2), "{words:?}");
        assert!(wrong.err.contains("usage: hard-eng learn"), "{}", wrong.err);
    }
    assert_eq!(app.learn(&[])?.code, Some(1), "nothing was stored");
    let mut words = WHY;
    words[1] = &just;
    assert_eq!(answer(&app, &id, &words)?.code, Some(0), "300 characters");
    Ok(())
}

fn escaped<'a>(rule: &'a str, file: &'a str, job: &'a str, by: &'a str) -> [&'a str; 9] {
    [
        "--escaped",
        "--rule",
        rule,
        "--file",
        file,
        "--missed-by",
        job,
        "--now-by",
        by,
    ]
}

#[test]
fn an_escaped_fault_is_recorded_only_with_a_known_job_and_a_test_or_rule_that_exists() -> Tested {
    let app = app("learn-escaped")?;
    write(&app.root, "test/old_test.dart", "void main() {}\n")?;
    git(&app.root, &["add", "test/old_test.dart"])?;
    git(&app.root, &["commit", "-q", "-m", "a test of the base"])?;
    name_the_base(&app.root)?;
    write(&app.root, "test/new_test.dart", "void main() {}\n")?;
    let base = git(&app.root, &["rev-parse", "HEAD"])?;

    let good = "test/new_test.dart";
    for (words, why) in [
        (escaped("null_value", MAIN, "tests", good), "dart-analyze"),
        (
            escaped("null_value", MAIN, "js-test", "test/no.dart"),
            "test/no.dart",
        ),
        (
            escaped("null_value", MAIN, "js-test", "test/old_test.dart"),
            "change",
        ),
        (
            escaped("null_value", MAIN, "js-test", "no-such-rule"),
            "no-such-rule",
        ),
        (
            escaped("null_value", "lib/no.dart", "js-test", good),
            "lib/no.dart",
        ),
        (
            escaped("null_value", "../report.json", "js-test", good),
            "--file",
        ),
        (escaped("null value", MAIN, "js-test", good), "--rule"),
    ] {
        let refused = app.learn(&words)?;
        assert_eq!(refused.code, Some(2), "{words:?} {}", refused.out);
        assert!(refused.err.contains(why), "{words:?} {}", refused.err);
        assert!(refused.err.contains("Next step: "), "{}", refused.err);
    }
    assert!(app.learn(&[])?.out.contains("Nothing is recorded"));

    let stored = app.learn(&escaped("null_value", MAIN, "dart-analyze", good))?;
    assert_eq!(stored.code, Some(0), "{}", stored.err);
    assert!(
        stored
            .out
            .contains("did NOT run the test on the faulty tree"),
        "{}",
        stored.out
    );
    let add = stored
        .out
        .lines()
        .find_map(|line| line.split_once("git worktree add ").map(|(_, rest)| rest))
        .ok_or("no worktree step")?;
    assert!(add.ends_with(&base), "{add}");
    assert!(stored.out.contains("fail"), "{}", stored.out);
    let rule = app.learn(&escaped("js-lint", MAIN, "js-lint", "no-debugger"))?;
    assert_eq!(rule.code, Some(0), "{}", rule.err);
    let own = app.learn(&escaped("sleep", MAIN, "own-rules", "fixed-waits-tests"))?;
    assert_eq!(own.code, Some(0), "{}", own.err);
    let typed = "./test/new_test.dart";
    let dotted = app.learn(&escaped("typed", "./lib/main.dart", "js-test", typed))?;
    assert_eq!(
        dotted.code,
        Some(0),
        "as a shell completes it: {}",
        dotted.err
    );

    let told = app.learn(&[])?;
    assert_eq!(told.code, Some(0), "{}", told.err);
    for part in [
        "null_value in lib/main.dart",
        "missed by dart-analyze",
        "found now by test/new_test.dart",
        "found now by no-debugger",
    ] {
        assert!(told.out.contains(part), "{part}\n{}", told.out);
    }
    Ok(())
}

#[test]
fn a_damaged_record_is_named_with_its_repair_and_changes_nothing_else() -> Tested {
    let app = app("learn-damaged")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    let record = record(&app.data)?;
    let whole = fs::read_to_string(&record)?;
    let changed = whole.replace("unused_import", "unused_imporT");
    assert_ne!(changed, whole);
    for damaged in ["not json", changed.as_str()] {
        fs::write(&record, damaged)?;
        let reason = app.fails(&session)?;
        let (before, line) = reason.rsplit_once('\n').ok_or("one line")?;
        let step = format!("`rm {}`", hard_eng::git::shell_word(&record));
        assert!(line.contains(&hard_eng::git::shown(&record)), "{reason}");
        assert!(line.contains(&step), "{reason}");
        assert!(is_silent(before), "{reason}");
        assert_eq!(fs::read_to_string(&record)?, damaged, "kept for a person");
        let told = app.learn(&[])?;
        assert_eq!(told.code, Some(2), "{}", told.out);
        assert!(told.err.contains(&step), "{}", told.err);
        assert_eq!(answer(&app, "00000000", &WHY)?.code, Some(2));
    }
    fs::remove_file(&record)?;
    second(&app, &session)?;
    Ok(())
}

#[test]
fn a_record_that_cannot_be_written_or_locked_changes_no_answer() -> Tested {
    let app = app("learn-unwritable")?;
    let session = app.session(Client::Claude);
    let folder = app.data.join("hard-eng/learn");
    write(&app.data, "hard-eng/learn", "a file is in the way")?;
    for _ in 0..3 {
        assert!(is_silent(&app.fails(&session)?), "cannot be written");
    }
    fs::remove_file(&folder)?;
    assert!(is_silent(&app.fails(&session)?));

    let lock = record(&app.data)?.with_extension("lock");
    let held = fs::File::create(&lock)?;
    held.lock()?;
    let before = fs::read(record(&app.data)?)?;
    for _ in 0..2 {
        assert!(is_silent(&app.fails(&session)?), "the lock is not free");
    }
    assert_eq!(fs::read(record(&app.data)?)?, before, "no count");
    drop(held);
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    Ok(())
}

#[test]
fn writers_at_the_same_time_lose_no_record() -> Tested {
    let app = app("learn-writers")?;
    write(&app.root, "test/new_test.dart", "void main() {}\n")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    let rules: Vec<String> = (0..12).map(|number| format!("fault_{number}")).collect();
    let file = record(&app.data)?;
    let held = fs::File::create(file.with_extension("lock"))?;
    held.lock()?;
    let before = fs::read(&file)?;
    std::thread::scope(|scope| -> Tested {
        let writers: Vec<_> = rules
            .iter()
            .map(|rule| {
                let words = escaped(rule, MAIN, "dart-analyze", "test/new_test.dart");
                let (root, data, path) = (&app.root, &app.data, &app.path);
                scope.spawn(move || {
                    let done =
                        learn(root, data, path, &words).map_err(|error| error.to_string())?;
                    assert_eq!(done.code, Some(0), "{}", done.err);
                    Ok::<(), String>(())
                })
            })
            .collect();
        std::thread::sleep(Duration::from_secs(3));
        let during = fs::read(&file)?;
        drop(held);
        for writer in writers {
            writer.join().map_err(|_| "a writer stopped")??;
        }
        assert!(during == before, "a writer did not wait for the lock");
        Ok(())
    })?;
    let told = app.learn(&[])?;
    for rule in &rules {
        let part = format!("{rule} in {MAIN}");
        assert!(told.out.contains(&part), "{part}\n{}", told.out);
    }
    assert!(told.out.contains("unused_import in lib/main.dart"));
    Ok(())
}

fn many(app: &App, count: usize, folder: &str) -> Tested {
    let names: Vec<String> = (0..count).map(|n| format!("{folder}/f{n}.dart")).collect();
    let all: Vec<Found> = names
        .iter()
        .map(|file| (file.as_str(), 1, "dead_code"))
        .collect();
    app.report(&all)
}

/// The count of the causes that `learn` tells.
fn causes(app: &App) -> Result<usize, Box<dyn Error>> {
    let told = app.learn(&[])?;
    Ok(told.out.matches("dead_code in ").count())
}

#[test]
fn the_record_holds_no_message_and_stays_inside_its_bounds() -> Tested {
    let app = app("learn-bounds")?;
    let session = app.session(Client::Claude);
    many(&app, 230, "lib")?;
    let reason = app.fails(&session)?;
    assert!(reason.contains("PRIVATE-MESSAGE"), "{reason}");
    let file = record(&app.data)?;
    let kept = fs::read_to_string(&file)?;
    assert!(!kept.contains("PRIVATE-MESSAGE"), "{kept}");
    assert_eq!(causes(&app)?, 200);

    let long = format!("lib/{}", "deep-folder-name/".repeat(12));
    many(&app, 190, &long)?;
    app.fails(&session)?;
    let size = fs::metadata(&file)?.len();
    assert!(size <= 64 * 1024, "{size}");
    let left = causes(&app)?;
    assert!(left > 50 && left < 190, "{left}");

    let other = file.with_file_name("of-an-old-branch.json");
    fs::write(&other, "{}")?;
    age(&other, 31)?;
    age(&file, 31)?;
    let told = app.learn(&[])?;
    assert!(told.out.contains("Nothing is recorded"), "{}", told.out);
    app.report(ONE)?;
    assert!(is_silent(&app.fails(&session)?), "an old record is gone");
    assert!(!other.exists(), "an old file goes with the next write");
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    Ok(())
}

#[test]
fn of_more_causes_than_fit_the_ones_that_came_again_are_kept() -> Tested {
    let app = app("learn-full")?;
    let session = app.session(Client::Codex);
    many(&app, 200, "lib")?;
    app.fails(&session)?;
    many(&app, 230, "lib")?;
    let second = app.fails(&session)?;
    let line = second.lines().next_back().unwrap_or_default();
    assert!(line.contains(" and 199 more. "), "{line}");
    let told = app.learn(&[])?;
    assert_eq!(told.out.matches(": 2 sightings, ").count(), 200);
    assert_eq!(answer(&app, &id_of(line)?, &WHY)?.code, Some(0));
    Ok(())
}

#[test]
fn the_lines_of_the_real_jobs_name_their_rule_and_file() -> Tested {
    let repo = workspace("learn-real")?;
    let session = Session::new(Client::Claude, &repo.root, &repo.xdg);
    let path: PathBuf = std::env::var_os("PATH").unwrap_or_default().into();
    repo.append(
        LIST,
        "\nexport const   dirty = 1;\nexport const wrong: number = \"\";\ndebugger;\n",
    )?;
    let first = session.blocked()?;
    assert!(is_silent(&first), "{first}");
    repo.append(LIST, "export const other = 2;\n")?;
    let second = session.blocked()?;
    let line = second.lines().next_back().unwrap_or_default();
    assert!(
        line.starts_with(&asks("format", LIST).replace(". Both", " and 2 more. Both")),
        "{second}"
    );
    let told = learn(&repo.root, &repo.xdg, &path, &[])?;
    for cause in ["format", "TS2322", "eslint(no-debugger)"] {
        let part = format!("{cause} in {LIST}: 2 sightings");
        assert!(told.out.contains(&part), "{part}\n{}", told.out);
    }
    Ok(())
}

/// An edit, and then a turn end that has nothing to block.
fn passes(app: &App, session: &Session) -> Tested {
    app.report(&[])?;
    app.edit()?;
    let reply = session.turn_end()?;
    assert_eq!(reply["decision"], Value::Null, "{reply}");
    Ok(())
}

#[test]
fn a_path_that_leaves_the_project_through_dots_is_kept_by_its_last_part() -> Tested {
    let app = app("learn-dots")?;
    let session = app.session(Client::Claude);
    app.report(&[
        (
            "../../../../home/someone/private/x.dart",
            1,
            "unused_import",
        ),
        ("lib/../lib/./main.dart", 1, "dead_code"),
    ])?;
    assert!(is_silent(&app.fails(&session)?));
    let kept = fs::read_to_string(record(&app.data)?)?;
    assert!(!kept.contains("home/someone"), "{kept}");
    let told = app.learn(&[])?.out;
    assert!(told.contains("unused_import in x.dart: "), "{told}");
    assert!(told.contains("dead_code in lib/main.dart: "), "{told}");
    Ok(())
}

#[test]
fn a_file_address_in_a_report_is_kept_as_a_path_of_the_project() -> Tested {
    let app = app("learn-address")?;
    let session = app.session(Client::Codex);
    let root = hard_eng::git::shown(&app.root.canonicalize()?);
    let inside = format!("file://{root}/{MAIN}");
    app.report(&[
        ("file:///home/someone/z.dart", 1, "unused_import"),
        (&inside, 1, "dead_code"),
    ])?;
    assert!(is_silent(&app.fails(&session)?));
    let kept = fs::read_to_string(record(&app.data)?)?;
    assert!(!kept.contains("home/someone"), "{kept}");
    let told = app.learn(&[])?.out;
    assert!(told.contains("unused_import in z.dart: "), "{told}");
    assert!(told.contains("dead_code in lib/main.dart: "), "{told}");
    Ok(())
}

#[test]
fn a_cause_that_had_no_finding_while_another_one_blocked_is_counted_when_it_is_back() -> Tested {
    let app = app("learn-gone")?;
    let session = app.session(Client::Claude);
    let all: &[Found] = &[
        (MAIN, 1, "unused_import"),
        (MAIN, 2, "unused_import"),
        (MAIN, 3, "unused_import"),
        ("lib/b.dart", 1, "dead_code"),
    ];
    app.report(all)?;
    assert!(is_silent(&app.fails(&session)?));
    app.report(&all[3..])?;
    last_asks(&app.fails(&session)?, "dead_code", "lib/b.dart")?;
    let file = record(&app.data)?;
    age(&file, 1)?;
    let before = fs::metadata(&file)?.modified()?;
    let mut other = app.session(Client::Codex);
    other.id = "the same files".into();
    assert!(is_silent(&other.blocked()?));
    assert_eq!(
        fs::metadata(&file)?.modified()?,
        before,
        "nothing new, so nothing is written"
    );
    app.report(ONE)?;
    last_asks(&app.fails(&session)?, "unused_import", MAIN)?;
    Ok(())
}

fn fifo(path: &Path) -> Tested {
    fs::remove_file(path).ok();
    let made = std::process::Command::new("mkfifo").arg(path).status()?;
    assert!(made.success());
    Ok(())
}

/// What `act` gives, and its time. A program that waits on the FIFO is freed after a while, so that the test fails and does not stand.
fn timed<T>(fifo: &Path, act: impl FnOnce() -> T) -> (T, Duration) {
    let (done, wait) = std::sync::mpsc::channel::<()>();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            if wait.recv_timeout(Duration::from_secs(20))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                let both_ends = fs::File::options().read(true).write(true).open(fifo);
                std::thread::sleep(Duration::from_secs(2));
                drop(both_ends);
            }
        });
        let at = std::time::Instant::now();
        let found = act();
        drop(done);
        (found, at.elapsed())
    })
}

/// Far under the 10 seconds of the hook, and far over what a loaded machine needs.
const FAST: Duration = Duration::from_secs(8);

#[test]
fn a_fifo_in_place_of_a_record_holds_no_turn_end() -> Tested {
    let app = app("learn-fifo-record")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    let file = record(&app.data)?;
    fifo(&file)?;
    let (reason, took) = timed(&file, || app.fails(&session));
    let reason = reason?;
    let step = format!("`rm {}`", hard_eng::git::shell_word(&file));
    assert!(reason.contains(&step), "{reason}");
    assert!(took < FAST, "{took:?}");
    let (passed, took) = timed(&file, || passes(&app, &session));
    passed?;
    assert!(took < FAST, "{took:?}");

    fs::remove_file(&file)?;
    let other = file.with_file_name("writing-1-1");
    fifo(&other)?;
    let (passed, took) = timed(&other, || passes(&app, &session));
    passed?;
    assert!(took < FAST, "a file of another ending: {took:?}");
    Ok(())
}

#[test]
fn a_fifo_in_place_of_the_lock_holds_no_turn_end() -> Tested {
    let app = app("learn-fifo-lock")?;
    let session = app.session(Client::Claude);
    assert!(is_silent(&app.fails(&session)?));
    let lock = record(&app.data)?.with_extension("lock");
    fifo(&lock)?;
    let (reason, took) = timed(&lock, || app.fails(&session));
    let reason = reason?;
    assert!(took < FAST, "{took:?} {reason}");
    assert!(
        reason.starts_with("lib/main.dart:1 unused_import"),
        "{reason}"
    );
    assert!(is_silent(&reason), "{reason}");
    let (refused, took) = timed(&lock, || answer(&app, "00000000", &WHY));
    let refused = refused?;
    assert_eq!(refused.code, Some(2), "{}", refused.out);
    assert!(refused.err.contains("cannot be locked"), "{}", refused.err);
    assert!(took < FAST, "{took:?}");
    Ok(())
}

#[test]
fn a_record_larger_than_any_that_is_written_is_refused() -> Tested {
    let app = app("learn-large")?;
    let session = app.session(Client::Codex);
    assert!(is_silent(&app.fails(&session)?));
    let file = record(&app.data)?;
    let whole = fs::read_to_string(&file)?;
    fs::write(&file, format!("{whole}{}", " ".repeat(64 * 1024)))?;
    let told = app.learn(&[])?;
    assert_eq!(told.code, Some(2), "{}", told.out);
    assert!(told.err.contains("cannot be read"), "{}", told.err);
    Ok(())
}

#[test]
fn an_old_record_or_a_half_written_one_with_an_open_count_starts_no_git_at_a_pass() -> Tested {
    let app = app("learn-old-open")?;
    let mut session = app.session(Client::Claude);
    let bin = app.root.with_file_name("counting");
    let log = app.root.with_file_name("started");
    let path = hard_eng::git::path_text(&app.path)?.to_owned();
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> {}\nPATH={}\nexec git \"$@\"\n",
        hard_eng::git::shell_word(&log),
        hard_eng::git::shell_word(&app.path)
    );
    write(&bin, "git", &script)?;
    let made = std::process::Command::new("chmod")
        .arg("+x")
        .arg(bin.join("git"))
        .status()?;
    assert!(made.success());
    let bin = hard_eng::git::path_text(&bin)?;
    session.env = vec![("PATH", format!("{bin}:{path}").into())];
    assert!(is_silent(&app.fails(&session)?));
    let file = record(&app.data)?;
    let open = fs::read(&file)?;
    age(&file, 31)?;
    let started = || -> Result<Vec<String>, Box<dyn Error>> {
        fs::remove_file(&log).ok();
        passes(&app, &session)?;
        Ok(fs::read_to_string(&log)?
            .lines()
            .map(str::to_owned)
            .collect())
    };
    started()?;
    let with_old = started()?;
    fs::remove_file(&file)?;
    let without = started()?;
    assert_eq!(with_old.len(), without.len(), "{with_old:#?}\n{without:#?}");
    fs::write(file.with_file_name("writing-1-1"), open)?;
    let with_temporary = started()?;
    assert_eq!(with_temporary.len(), without.len(), "{with_temporary:#?}");
    Ok(())
}

#[test]
fn a_pass_after_the_answer_ends_what_the_answer_was_not_enough_for() -> Tested {
    let app = app("learn-answer-pass")?;
    let session = app.session(Client::Claude);
    let id = second(&app, &session)?;
    assert_eq!(answer(&app, &id, &WHY)?.code, Some(0));
    passes(&app, &session)?;
    app.report(ONE)?;
    second(&app, &session)?;

    passes(&app, &session)?;
    assert_eq!(answer(&app, &id, &WHY)?.code, Some(0));
    passes(&app, &session)?;
    app.report(ONE)?;
    second(&app, &session)?;

    assert_eq!(answer(&app, &id, &WHY)?.code, Some(0));
    assert!(is_silent(&app.fails(&session)?));
    let back = app.fails(&session)?;
    assert!(back.contains("was not enough"), "no pass between: {back}");
    Ok(())
}

#[test]
fn the_command_asks_for_an_answer_as_long_as_the_turn_end_does() -> Tested {
    let app = app("learn-still-open")?;
    let session = app.session(Client::Codex);
    let id = second(&app, &session)?;
    assert_eq!(answer(&app, &id, &WHY)?.code, Some(0));
    assert!(is_silent(&app.fails(&session)?));
    assert_eq!(app.learn(&[])?.code, Some(0));
    assert!(app.fails(&session)?.contains("was not enough"));
    let told = app.learn(&[])?;
    assert_eq!(told.code, Some(1), "{}", told.out);
    assert!(told.out.contains("the question is back"), "{}", told.out);
    assert!(told.out.contains("Next step: "), "{}", told.out);
    assert_eq!(answer(&app, &id, &WHY)?.code, Some(0));
    let told = app.learn(&[])?;
    assert_eq!(told.code, Some(0), "{}", told.out);
    assert!(!told.out.contains("the question is back"), "{}", told.out);
    Ok(())
}

#[test]
fn an_answered_cause_stays_in_a_full_record() -> Tested {
    let app = app("learn-answer-full")?;
    let session = app.session(Client::Claude);
    let long = format!("lib/{}", "deep-folder-name/".repeat(12));
    many(&app, 200, &long)?;
    app.fails(&session)?;
    // Of causes of one age and count, the one with the first key is the first to go.
    let kept: Value = serde_json::from_str(&fs::read_to_string(record(&app.data)?)?)?;
    let causes = kept["record"]["causes"].as_object().ok_or("no causes")?;
    let first = causes.keys().min().and_then(|key| key.get(..8));
    let first = first.ok_or("no cause")?;
    let texts = ["é", "è", "ê"].map(|letter| letter.repeat(300));
    let words = [
        "--assumed",
        &texts[0],
        "--seen",
        &texts[1],
        "--result",
        &texts[2],
    ];
    let stored = answer(&app, first, &words)?;
    assert_eq!(stored.code, Some(0), "{}", stored.err);
    let told = app.learn(&[])?.out;
    let line = told.lines().find(|line| line.starts_with(first));
    assert!(
        line.is_some_and(|line| line.contains(&texts[0])),
        "the answer for {first} is gone"
    );
    Ok(())
}

#[test]
fn a_rule_is_named_as_the_report_shows_it() -> Tested {
    let app = app("learn-shown-rule")?;
    for rule in [
        "eslint(no-debugger)",
        "typescript(no-explicit-any)",
        "react-hooks(rules-of-hooks)",
        "jsx-a11y(alt-text)",
        "next(google-font-display)",
        "unicorn(prefer-date-now)",
        "oxc(approx-constant)",
        "react(jsx-key)",
    ] {
        let stored = app.learn(&escaped("js-lint", MAIN, "js-lint", rule))?;
        assert_eq!(stored.code, Some(0), "{rule}: {}", stored.err);
    }
    for rule in [
        "eslint(no-such-rule)",
        "unicorn(no-debugger)",
        "eslint(no-debugger",
    ] {
        let refused = app.learn(&escaped("js-lint", MAIN, "js-lint", rule))?;
        assert_eq!(refused.code, Some(2), "{rule}: {}", refused.out);
    }
    Ok(())
}

/// The asking line of a second failure of `file`.
fn asked_of(name: &str, file: &str) -> Result<(String, String), Box<dyn Error>> {
    let app = app(name)?;
    let session = app.session(Client::Claude);
    app.report(&[(file, 1, "unused_import")])?;
    assert!(is_silent(&app.fails(&session)?));
    let reason = app.fails(&session)?;
    let line = reason.lines().next_back().unwrap_or_default().to_owned();
    Ok((line, reason))
}

#[test]
fn the_question_quotes_the_file_name_and_cuts_a_long_one() -> Tested {
    let odd = "lib/a \"b\" c.dart";
    let (line, reason) = asked_of("learn-quoted", odd)?;
    let quoted = format!("unused_import in {odd:?}. Both");
    assert!(line.contains(&quoted), "{reason}");

    let long = format!("lib/{}.dart", "é".repeat(300));
    let (line, reason) = asked_of("learn-long-name", &long)?;
    let end: String = long.chars().skip(long.chars().count() - 200).collect();
    // The cut of the long report line takes the rule, so the job stands for it.
    let cut = format!("dart-analyze in ...{end:?}. Both");
    assert!(line.contains(&cut), "{reason}");
    Ok(())
}

#[test]
fn an_unknown_id_names_at_most_ten_causes() -> Tested {
    let app = app("learn-many-known")?;
    let session = app.session(Client::Codex);
    many(&app, 13, "lib")?;
    app.fails(&session)?;
    let refused = answer(&app, "00000000", &WHY)?;
    assert_eq!(refused.code, Some(2), "{}", refused.out);
    assert_eq!(
        refused.err.matches("(dead_code in ").count(),
        10,
        "{}",
        refused.err
    );
    assert!(refused.err.contains(" and 3 more"), "{}", refused.err);
    Ok(())
}

#[test]
fn an_escaped_fault_needs_a_file_of_the_base_and_says_what_was_checked() -> Tested {
    let app = app("learn-on-base")?;
    write(&app.root, "lib/old.dart", "void old() {}\n")?;
    git(&app.root, &["add", "lib/old.dart"])?;
    git(
        &app.root,
        &["commit", "-q", "-m", "an old file of the base"],
    )?;
    name_the_base(&app.root)?;
    fs::remove_file(app.root.join("lib/old.dart"))?;
    write(&app.root, "lib/new.dart", "void added() {}\n")?;
    write(&app.root, "test/new_test.dart", "void main() {}\n")?;
    app.edit()?;
    let good = "test/new_test.dart";
    for (file, by, why) in [
        ("lib/new.dart", good, "base branch"),
        (good, "no-debugger", "base branch"),
        ("lib", good, "base branch"),
        (MAIN, MAIN, "--now-by"),
        (MAIN, "./lib//main.dart", "--now-by"),
    ] {
        let refused = app.learn(&escaped("null_value", file, "js-test", by))?;
        assert_eq!(refused.code, Some(2), "{file} {by} {}", refused.out);
        assert!(refused.err.contains(why), "{file} {by} {}", refused.err);
        assert!(refused.err.contains("Next step: "), "{}", refused.err);
    }
    assert!(app.learn(&[])?.out.contains("Nothing is recorded"));

    for (file, by, found_by) in [
        (MAIN, good, "a file of the change against the base"),
        ("lib/old.dart", "no-debugger", "a known rule"),
    ] {
        let stored = app.learn(&escaped("null_value", file, "js-test", by))?;
        assert_eq!(stored.code, Some(0), "{}", stored.err);
        for part in [
            format!("as you state, null_value in {file} reached the base branch"),
            format!(
                "Checked: {file} is a file of the base branch, js-test is a job and {by} is {found_by}. Nothing else was checked"
            ),
        ] {
            assert!(stored.out.contains(&part), "{part}\n{}", stored.out);
        }
        assert!(!stored.out.contains("These facts"), "{}", stored.out);
    }
    Ok(())
}

#[test]
fn the_same_escaped_fault_is_stored_once_also_from_a_folder_of_the_project() -> Tested {
    let app = app("learn-again")?;
    let words = escaped("null_value", MAIN, "dart-analyze", "no-debugger");
    for _ in 0..2 {
        let stored = app.learn(&words)?;
        assert_eq!(stored.code, Some(0), "{}", stored.err);
    }
    let below = learn(&app.root.join("lib"), &app.data, &app.path, &words)?;
    assert_eq!(below.code, Some(0), "{}", below.err);
    let told = app.learn(&[])?.out;
    assert_eq!(told.matches("escaped ").count(), 1, "{told}");
    let other = app.learn(&escaped("null_value", MAIN, "dart-analyze", "no-var"))?;
    assert_eq!(other.code, Some(0), "{}", other.err);
    let told = app.learn(&[])?.out;
    assert_eq!(told.matches("escaped ").count(), 2, "{told}");
    Ok(())
}

#[test]
fn two_repositories_with_a_branch_of_one_name_keep_their_own_records() -> Tested {
    let one = app("learn-repository-one")?;
    let mut two = app("learn-repository-two")?;
    two.data.clone_from(&one.data);
    assert!(is_silent(&one.fails(&one.session(Client::Claude))?));
    two.edit()?;
    let mut session = two.session(Client::Claude);
    session.id = "of the second repository".into();
    assert!(is_silent(&two.fails(&session)?), "another repository");
    assert_eq!(files(&one.data.join("hard-eng/learn"), "json").len(), 2);
    Ok(())
}

#[test]
fn another_worktree_of_the_branch_goes_on_with_the_same_count() -> Tested {
    let app = app("learn-worktree")?;
    assert!(is_silent(&app.fails(&app.session(Client::Claude))?));
    git(&app.root, &["switch", "-q", "--detach"])?;
    let other = app.root.with_file_name("other");
    let place = hard_eng::git::path_text(&other)?;
    git(&app.root, &["worktree", "add", "-q", place, "work"])?;
    let packages = ".dart_tool/package_config.json";
    let config = fs::read_to_string(app.root.join(packages))?;
    write(&other, packages, &config)?;
    write(&other, MAIN, "void main() { }\n// in the other worktree\n")?;
    let mut session = app.session(Client::Codex);
    session.id = "in the other worktree".into();
    session.root.clone_from(&other);
    session.cwd = other;
    last_asks(&session.blocked()?, "unused_import", MAIN)?;
    Ok(())
}

#[test]
fn two_projects_of_one_repository_keep_their_own_causes_and_counts() -> Tested {
    let app = app("learn-projects")?;
    let config = fs::read_to_string(app.root.join(".dart_tool/package_config.json"))?;
    let project = |name: &str, edits: usize| -> Result<App, Box<dyn Error>> {
        let root = app.root.join("mono").join(name);
        write(&root, "AGENTS.md", &hard_eng::install::marked_block())?;
        write(&root, "pubspec.yaml", "name: app\n")?;
        write(&root, MAIN, "void main() {}\n")?;
        write(&root, ".dart_tool/package_config.json", &config)?;
        Ok(App {
            root,
            data: app.data.clone(),
            path: app.path.clone(),
            edits: std::cell::Cell::new(edits),
        })
    };
    let (one, two) = (project("one", 0)?, project("two", 100)?);
    git(&app.root, &["add", "-A"])?;
    git(&app.root, &["commit", "-q", "-m", "two projects"])?;
    name_the_base(&app.root)?;
    let first = one.session(Client::Claude);
    let mut other = two.session(Client::Claude);
    other.id = "of the second project".into();

    app.report(&[(MAIN, 1, "unused_import"), (MAIN, 2, "unused_import")])?;
    assert!(is_silent(&one.fails(&first)?));
    assert!(
        is_silent(&two.fails(&other)?),
        "the same rule and file name"
    );
    let told = app.learn(&[])?.out;
    for name in ["one", "two"] {
        let part = format!("unused_import in {MAIN} of the project mono/{name}/: 1 sighting");
        assert!(told.contains(&part), "{part}\n{told}");
    }

    app.report(&[])?;
    two.edit()?;
    let reply = other.turn_end()?;
    assert_eq!(reply["decision"], Value::Null, "{reply}");
    app.report(ONE)?;
    assert!(
        is_silent(&one.fails(&first)?),
        "fewer findings than at the first sighting"
    );
    last_asks(&one.fails(&first)?, "unused_import", MAIN)?;

    let from = app.root.join("mono/one/lib");
    let words = escaped("null_value", MAIN, "dart-analyze", "no-debugger");
    let stored = learn(&from, &app.data, &app.path, &words)?;
    assert_eq!(stored.code, Some(0), "{}", stored.err);
    let told = app.learn(&[])?.out;
    let part = "null_value in lib/main.dart of the project mono/one/, missed by";
    assert!(told.contains(part), "{told}");

    fs::remove_file(app.root.join("AGENTS.md"))?;
    let outside = app.learn(&words)?;
    assert_eq!(outside.code, Some(2), "{}", outside.out);
    assert!(
        outside.err.contains("--root <project folder>"),
        "{}",
        outside.err
    );
    Ok(())
}
