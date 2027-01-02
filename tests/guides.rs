mod named;
mod scratch;

use hard_eng::cli::usages;
use hard_eng::guard::{self, Place};
use hard_eng::guides::{GUIDES, PAGES};
use hard_eng::install::marked_block;
use hard_eng::web_guide::{maker_topics, text};
use hard_eng::work::tool_command;
use nix::sys::stat::Mode;
use nix::unistd::mkfifo;
use std::collections::BTreeSet;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

type Tested = Result<(), Box<dyn Error>>;

/// A longer line is cut by the search tools of the agents.
const MOST_LINE: usize = 600;

fn read(words: &[&str], at: &Path) -> Result<Output, Box<dyn Error>> {
    Ok(named::named(env!("CARGO_BIN_EXE_hard-eng"))
        .arg("read")
        .args(words)
        .current_dir(at)
        .output()?)
}

fn passed(out: Output) -> Result<String, Box<dyn Error>> {
    if !out.status.success() {
        return Err(String::from_utf8(out.stderr)?.into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn refused(out: Output) -> Result<String, Box<dyn Error>> {
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(out.stdout.is_empty() || !out.stderr.is_empty(), "{out:?}");
    Ok(String::from_utf8(out.stderr)?)
}

/// What is wrong with the size of a text.
fn size_fault(name: &str, text: &str, limit: usize) -> Option<String> {
    if text.len() > limit {
        return Some(format!("{name} has {} bytes of {limit}", text.len()));
    }
    let long = text.lines().position(|line| line.len() > MOST_LINE)?;
    Some(format!(
        "{name} line {} is over {MOST_LINE} bytes",
        long + 1
    ))
}

#[test]
fn each_guide_keeps_its_byte_limit() {
    let faults: Vec<_> = GUIDES
        .iter()
        .filter_map(|guide| size_fault(guide.name, guide.text, guide.limit))
        .collect();
    assert_eq!(faults, Vec::<String>::new());
    let all: usize = GUIDES.iter().map(|guide| guide.limit).sum();
    assert!(all <= 8_350, "the limits of all guides add up to {all}");
}

#[test]
fn each_file_of_the_folder_is_a_guide_with_a_limit() -> Tested {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("text/guides");
    let mut files: BTreeSet<OsString> = BTreeSet::new();
    for file in fs::read_dir(folder)? {
        files.insert(file?.file_name());
    }
    let named: BTreeSet<OsString> = GUIDES
        .iter()
        .map(|g| format!("{}.md", g.name).into())
        .collect();
    assert_eq!(files, named);
    assert_eq!(named.len(), GUIDES.len(), "a name stands two times");
    Ok(())
}

#[test]
fn each_page_of_the_set_up_is_listed_and_printed_as_it_is() -> Tested {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("text/pages");
    let mut files: BTreeSet<OsString> = BTreeSet::new();
    for file in fs::read_dir(folder)? {
        files.insert(file?.file_name());
    }
    let named: BTreeSet<OsString> = PAGES
        .iter()
        .map(|page| format!("{}.md", page.name).into())
        .collect();
    assert_eq!(files, named);
    let list = passed(read(&[], Path::new("."))?)?;
    for page in PAGES {
        assert!(GUIDES.iter().all(|guide| guide.name != page.name));
        assert!(list.contains(&format!("- {}: {}.", page.name, page.about)));
        assert_eq!(passed(read(&[page.name], Path::new("/"))?)?, page.text);
    }
    Ok(())
}

/// Every text for agents that is part of the program.
fn texts() -> Vec<(&'static str, String)> {
    let mut all: Vec<_> = GUIDES.iter().map(|g| (g.name, g.text.to_owned())).collect();
    all.extend(PAGES.iter().map(|page| (page.name, page.text.to_owned())));
    all.push(("block", marked_block()));
    all
}

/// The text between back quotes, and each line of a code block for a shell.
fn code(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    for line in text.lines() {
        if let Some(kind) = line.trim_start().strip_prefix("```") {
            fence = fence.is_none().then_some(kind);
        } else if let Some(kind) = fence {
            if ["sh", "bash"].contains(&kind) {
                found.push(line.to_owned());
            }
        } else {
            found.extend(line.split('`').skip(1).step_by(2).map(str::to_owned));
        }
    }
    found
}

/// Why no form of the usage takes these words of a text.
fn form_fault(words: &str) -> Option<String> {
    let words = words
        .strip_prefix("hard-eng ")
        .filter(|words| *words != "help")?;
    let name = words.split(' ').next().unwrap_or_default();
    let flags = |form: &str| -> BTreeSet<String> {
        let split = |c: char| c.is_whitespace() || "[]|".contains(c);
        let all = form
            .split(split)
            .filter(|word| word.starts_with("--") && word.len() > 2);
        all.map(str::to_owned).collect()
    };
    let used = flags(words);
    let forms: Vec<String> = usages()
        .iter()
        .flat_map(|usage| {
            let line = usage.lines().next().unwrap_or_default();
            line.trim_start_matches("usage: hard-eng ").split(" | ")
        })
        .flat_map(|form| {
            let (names, rest) = form.split_once(' ').unwrap_or((form, ""));
            names
                .split('|')
                .map(move |name| format!("{name} {rest}"))
                .collect::<Vec<_>>()
        })
        .filter(|form| form.split(' ').next() == Some(name))
        .collect();
    if forms.is_empty() {
        return Some(format!("no command {name}"));
    }
    let fits = forms.iter().any(|form| used.is_subset(&flags(form)));
    (!fits).then(|| format!("no form of {name} takes {used:?}"))
}

#[test]
fn each_command_of_the_program_in_a_text_is_one_that_the_program_takes() {
    let mut count = 0;
    for (name, text) in texts() {
        for words in code(&text) {
            count += usize::from(words.starts_with("hard-eng "));
            assert_eq!(form_fault(&words), None, "{name}: {words}");
        }
    }
    assert!(count > 20, "{count} commands were read");
    for wrong in [
        "hard-eng ship --pr 1",
        "hard-eng merge --plan <plan>",
        "hard-eng review --base <commit> --close",
    ] {
        assert!(form_fault(wrong).is_some(), "{wrong}");
    }
}

/// The first command of a text that the guard refuses.
fn refused_order(text: &str) -> Option<String> {
    let place = Place {
        base: &|| vec!["main".to_owned()],
        is_whole: &|_| false,
        is_project: &|| true,
        in_background: false,
        packaged: &|_| Vec::new(),
        has: &|_, _| false,
        unmerged: &|_, _| None,
        untried: &|_, _| None,
        data: &String::new,
    };
    code(text)
        .into_iter()
        .find(|words| guard::refusal(words, &place).is_some())
}

#[test]
fn no_text_gives_an_order_that_the_guard_refuses() -> Tested {
    for (name, text) in texts() {
        assert_eq!(refused_order(&text), None, "{name}");
        let words = text.to_lowercase();
        for order in ["poll", "foreground loop", "in the foreground", "sleep "] {
            assert!(!words.contains(order), "{name} says {order:?}");
        }
    }
    let makers = maker_topics(None)?;
    assert!(!makers.is_empty());
    for topic in makers {
        assert_eq!(refused_order(&text(&topic.name)?), None, "{}", topic.name);
    }
    for planted in [
        "Wait with `until gh pr checks 5; do sleep 10; done`.",
        "```sh\ngit push --no-verify\n```",
        "Then run `gh pr merge 5`.",
        "Stage it with `git add -A`.",
    ] {
        assert!(refused_order(planted).is_some(), "{planted}");
    }
    Ok(())
}

#[test]
fn the_block_and_the_list_name_every_guide() -> Tested {
    let block = marked_block();
    let list = passed(read(&[], Path::new("."))?)?;
    for guide in GUIDES {
        let is_named = |text: &str| {
            let mut words = text.split(|c: char| !(c.is_alphanumeric() || c == '-'));
            words.any(|word| word == guide.name)
        };
        assert!(is_named(&block), "the block lacks {}", guide.name);
        assert!(list.contains(&format!("- {}: {}", guide.name, guide.when)));
    }
    assert!(block.contains("web:") && list.contains("- web <words>:"));
    let makers = "- makers <words>: Supabase, Appwrite.";
    assert!(block.contains(" makers: Supabase, Appwrite.") && list.contains(makers));
    assert!(makers.len() <= 60);
    let used = usages().join("\n");
    assert!(used.contains("read [<guide>|web|makers]"), "{used}");
    Ok(())
}

#[test]
fn the_block_and_the_guide_plan_name_the_same_changes_that_need_a_plan() -> Tested {
    let block = marked_block();
    let guide = GUIDES.iter().find(|guide| guide.name == "plan");
    let guide = guide.ok_or("no guide plan")?.text;
    for (text, start) in [(block.as_str(), "- plan:"), (guide, "A small change")] {
        let line = text.lines().find(|line| line.starts_with(start));
        let line = line.ok_or(start)?;
        for case in [
            "documents",
            "3 files",
            "20 ",
            "added, deleted or renamed",
            "test file,",
            "settings",
            "script",
            "lock file",
            "migration",
            "agent instruction",
            "Test files that only gain lines do not count, new ones too",
        ] {
            assert!(line.contains(case), "{case}: {line}");
        }
    }
    Ok(())
}

#[test]
fn a_guide_is_printed_as_it_is_and_the_same_each_time() -> Tested {
    for guide in GUIDES {
        for _ in 0..2 {
            assert_eq!(passed(read(&[guide.name], Path::new("/"))?)?, guide.text);
        }
    }
    let said = refused(read(&["plam"], Path::new("."))?)?;
    assert!(
        said.contains("Next step:") && said.contains("- plan:"),
        "{said}"
    );
    // The last word of a web guide is enough when no other guide ends with it.
    let whole = passed(read(&["ui-behaviors/motion"], Path::new("."))?)?;
    assert_eq!(passed(read(&["motion"], Path::new("."))?)?, whole);
    let wrong = read(&["plan", "build"], Path::new("."))?;
    assert_eq!(wrong.status.code(), Some(2));
    Ok(())
}

fn project(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    fs::create_dir_all(root.join(".agents/guides"))?;
    Ok(root)
}

#[test]
fn the_own_lines_of_a_project_follow_the_guide_and_stay_as_they_are() -> Tested {
    let root = project("guides-own")?;
    let file = root.join(".agents/guides/ship.md");
    fs::write(&file, "- Send the build to the test group first.\n")?;
    let said = passed(read(&["ship"], &root)?)?;
    let end = "\nLines of this project:\n- Send the build to the test group first.\n";
    assert!(said.starts_with("# Ship") && said.ends_with(end), "{said}");
    let given = root.to_str().ok_or("not UTF-8")?;
    assert_eq!(
        passed(read(&["ship", "--root", given], Path::new("/"))?)?,
        said
    );
    assert!(!passed(read(&["plan"], &root)?)?.contains("Lines of this project"));
    assert_eq!(
        fs::read_to_string(&file)?,
        "- Send the build to the test group first.\n"
    );
    Ok(())
}

/// A project whose AGENTS.md is near its limit is stopped by an update alone when this text grows. The number is the
/// size in 0.1.34, and it may only go down.
#[test]
fn the_text_in_agents_md_never_grows() {
    let size = include_str!("../text/block.md").len();
    assert!(size <= 1_748, "{size}");
}

/// A project with a pinned program has no `hard-eng` on the `PATH`.
#[test]
fn a_guide_names_the_program_as_the_project_starts_it() -> Tested {
    let root = project("guides-start")?;
    assert!(passed(read(&["build"], &root)?)?.contains("`hard-eng check --base"));
    fs::create_dir_all(root.join(".he"))?;
    fs::write(root.join(".he/hard-eng"), "#!/bin/sh\n")?;
    for name in ["build", "plan", "ship"] {
        let text = passed(read(&[name], &root)?)?;
        assert!(text.contains("`.he/hard-eng "), "{name}: {text}");
        assert!(!text.contains("`hard-eng "), "{name}: {text}");
    }
    Ok(())
}

#[test]
fn own_lines_that_cannot_be_shown_are_named_after_the_guide() -> Tested {
    let root = project("guides-unread")?;
    let file = root.join(".agents/guides/plan.md");
    fs::write(root.join("else.md"), "other text\n")?;
    let long = "a line\n".repeat(400);
    for (case, bytes) in [
        ("too long", Some(long.as_bytes())),
        ("not UTF-8", Some(&[0xff, 0xfe][..])),
        ("a link", None),
    ] {
        fs::remove_file(&file).ok();
        match bytes {
            Some(bytes) => fs::write(&file, bytes)?,
            None => symlink(root.join("else.md"), &file)?,
        }
        let out = read(&["plan"], &root)?;
        assert_eq!(out.status.code(), Some(1), "{case}");
        assert!(
            String::from_utf8(out.stdout)?.starts_with("# Plan"),
            "{case}"
        );
        let said = String::from_utf8(out.stderr)?;
        assert!(
            said.contains("plan.md") && said.contains("Next step:"),
            "{case}: {said}"
        );
    }
    Ok(())
}

#[test]
fn a_folder_below_the_project_shows_the_own_lines_of_the_project() -> Tested {
    let root = project("guides-below")?;
    fs::write(
        root.join(".agents/guides/ship.md"),
        "- Tell the test group.\n",
    )?;
    let below = root.join("apps/web");
    fs::create_dir_all(&below)?;
    let git = tool_command(Path::new("git"), &root)
        .args(["init", "-q"])
        .status()?;
    assert!(git.success());
    assert!(!passed(read(&["ship"], &below)?)?.contains("Tell the test group."));
    fs::write(root.join("AGENTS.md"), marked_block())?;
    let said = passed(read(&["ship"], &below)?)?;
    assert!(said.ends_with("\n- Tell the test group.\n"), "{said}");
    let given = below.to_str().ok_or("not UTF-8")?;
    let at_root = passed(read(&["ship", "--root", given], Path::new("/"))?)?;
    assert!(!at_root.contains("Tell the test group."), "{at_root}");
    Ok(())
}

/// The output of `read`, which must end. A program that waits on a file is killed.
fn ended(mut command: Command) -> Result<Output, Box<dyn Error>> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let started = Instant::now();
    while child.try_wait()?.is_none() {
        if started.elapsed() > Duration::from_secs(20) {
            child.kill()?;
            child.wait()?;
            return Err("`read` did not end".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(child.wait_with_output()?)
}

#[test]
fn an_own_file_that_is_a_pipe_or_far_too_long_is_refused_and_not_read() -> Tested {
    let root = project("guides-pipe")?;
    let file = root.join(".agents/guides/plan.md");
    mkfifo(&file, Mode::S_IRUSR | Mode::S_IWUSR)?;
    let mut command = named::named(env!("CARGO_BIN_EXE_hard-eng"));
    command.args(["read", "plan"]).current_dir(&root);
    let said = refused(ended(command)?)?;
    assert!(said.contains("plan.md is not a plain file"), "{said}");

    fs::remove_file(&file)?;
    fs::File::create(&file)?.set_len(3 << 30)?;
    // With 1 GiB of memory the program cannot hold the file.
    let mut command = Command::new("sh");
    command
        .args(["-c", "ulimit -v 1048576 && exec \"$0\" read plan"])
        .arg(env!("CARGO_BIN_EXE_hard-eng"))
        .current_dir(&root);
    let said = refused(ended(command)?)?;
    assert!(said.contains("has 3221225472 bytes"), "{said}");
    fs::remove_file(&file)?;
    Ok(())
}

#[test]
fn an_own_file_with_the_name_of_no_guide_is_named() -> Tested {
    let root = project("guides-names")?;
    let folder = root.join(".agents/guides");
    for name in ["ship.md", ".DS_Store"] {
        fs::write(folder.join(name), "- A line.\n")?;
    }
    let out = read(&["plan"], &root)?;
    assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
    for name in ["Plan.md", "plans.md", "web.md", "build.txt"] {
        fs::write(folder.join(name), "- A rule.\n")?;
    }
    let out = read(&["plan"], &root)?;
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8(out.stdout)?.starts_with("# Plan"));
    let said = String::from_utf8(out.stderr)?;
    for name in ["Plan.md", "plans.md", "web.md", "build.txt"] {
        assert!(said.contains(name), "{name}: {said}");
    }
    assert!(
        !said.contains("ship.md") && !said.contains(".DS_Store"),
        "{said}"
    );
    Ok(())
}

#[test]
fn own_lines_behind_a_linked_folder_are_not_shown() -> Tested {
    for (name, linked) in [("agents", ".agents"), ("folder", ".agents/guides")] {
        let root = scratch::scratch(&format!("guides-linked-{name}"))?;
        let elsewhere = root.join("elsewhere");
        let link = root.join(linked);
        let below = Path::new(".agents/guides").strip_prefix(linked)?;
        fs::create_dir_all(elsewhere.join(below))?;
        fs::write(elsewhere.join(below).join("plan.md"), "- Other text.\n")?;
        fs::create_dir_all(link.parent().ok_or("no parent")?)?;
        symlink(&elsewhere, &link)?;
        let out = read(&["plan"], &root)?;
        assert_eq!(out.status.code(), Some(1), "{linked}");
        assert!(!String::from_utf8(out.stdout)?.contains("Other text"));
        assert!(String::from_utf8(out.stderr)?.contains("is a symbolic link"));
    }
    Ok(())
}

#[test]
fn the_web_guides_are_found_by_words_and_read_by_name() -> Tested {
    let at = Path::new("/");
    let found = passed(read(&["web", "modal", "dialog"], at)?)?;
    let first = found.lines().next().ok_or("no line")?;
    let name = first
        .trim_start_matches("- ")
        .split(' ')
        .next()
        .ok_or("no name")?;
    assert!(name.contains("dialog"), "{found}");
    assert!(found.lines().count() <= 9, "{found}");
    assert!(passed(read(&[name], at)?)?.contains("showModal"));
    let areas = passed(read(&["web"], at)?)?;
    assert!(areas.contains("- forms: "), "{areas}");
    assert!(
        areas.contains("Licence: `hard-eng read web/LICENSE`."),
        "{areas}"
    );
    let licence = passed(read(&["web/LICENSE"], at)?)?;
    assert!(
        licence.contains("Creative Commons Attribution 4.0"),
        "{licence}"
    );
    for wrong in [&["web", "qzxqzx"][..], &["css/no-such-guide"]] {
        assert!(
            refused(read(wrong, at)?)?.contains("Next step:"),
            "{wrong:?}"
        );
    }
    Ok(())
}

#[test]
fn a_guide_of_each_maker_is_found_by_words_and_printed() -> Tested {
    let at = Path::new("/");
    let areas = passed(read(&["makers"], at)?)?;
    for area in [
        "- appwrite: ",
        "- supabase: ",
        "- supabase-postgres: ",
        "Licence: `hard-eng read supabase/LICENSE`, `hard-eng read appwrite/LICENSE`.",
    ] {
        assert!(areas.contains(area), "{areas}");
    }
    for (words, name, inside) in [
        (&["supabase", "auth"][..], "supabase/supabase", "# Supabase"),
        (
            &["row", "level", "security"],
            "supabase-postgres/security-rls-basics",
            "row level security",
        ),
        (
            &["connection", "pooling"],
            "supabase-postgres/conn-pooling",
            "PgBouncer",
        ),
        (
            &["appwrite", "python"],
            "appwrite/python",
            "pip install appwrite",
        ),
        (&["appwrite", "cli"], "appwrite/cli", "appwrite.config.json"),
    ] {
        let found = passed(read(&[&["makers"][..], words].concat(), at)?)?;
        let first: Vec<&str> = found
            .lines()
            .take(2)
            .filter_map(|line| line.trim_start_matches("- ").split(' ').next())
            .collect();
        assert!(first.contains(&name), "{words:?}: {found}");
        assert!(found.lines().count() <= 10, "{found}");
        assert!(passed(read(&[name], at)?)?.contains(inside), "{name}");
    }
    let all = passed(read(&["makers", "appwrite"], at)?)?;
    for language in ["dart", "rust", "swift", "typescript"] {
        assert!(all.contains(&format!("appwrite/{language}")), "{all}");
    }
    let areas_of_web = passed(read(&["web"], at)?)?;
    assert!(
        !areas_of_web.contains("supabase") && !areas_of_web.contains("appwrite"),
        "{areas_of_web}"
    );
    assert!(passed(read(&["supabase/LICENSE"], at)?)?.contains("MIT License"));
    assert!(passed(read(&["appwrite/LICENSE"], at)?)?.contains("Neither the name of"));
    for wrong in [&["makers", "qzxqzx"][..], &["appwrite/no-such-guide"]] {
        assert!(
            refused(read(wrong, at)?)?.contains("Next step:"),
            "{wrong:?}"
        );
    }
    let flag = read(&["makers", "--all"], at)?;
    assert_eq!(flag.status.code(), Some(2));
    Ok(())
}

/// Two lessons of an app rebuilt by agents: a new message must not move what a second person reads, and a lower time is luck until it beats the spread of the base.
#[test]
fn the_guides_ask_for_a_kept_place_and_a_speed_gain_past_the_spread() -> Tested {
    for (guide, words) in [
        (
            "journeys",
            "a second one sees it without losing their place",
        ),
        (
            "plan",
            "A speed gain counts only past the base's spread over 3 runs",
        ),
    ] {
        let out = read(&[guide], Path::new("/"))?;
        assert!(out.status.success(), "{out:?}");
        let text = String::from_utf8(out.stdout)?;
        assert!(text.contains(words), "{text}");
    }
    Ok(())
}

/// The old skills for journeys and agent texts came back as guides, because agents with them did better on the same tasks.
#[test]
fn the_guides_for_journeys_and_agent_texts_are_read_by_name() -> Tested {
    let out = read(&["journeys"], Path::new("/"))?;
    assert!(out.status.success(), "{out:?}");
    let journeys = String::from_utf8(out.stdout)?;
    assert_eq!(journeys, include_str!("../text/guides/journeys.md"));
    assert!(journeys.contains("A, B, C, back to A"), "{journeys}");
    let out = read(&["agent-texts"], Path::new("/"))?;
    assert!(out.status.success(), "{out:?}");
    let texts = String::from_utf8(out.stdout)?;
    assert_eq!(texts, include_str!("../text/guides/agent-texts.md"));
    assert!(
        texts.contains("can a check, a type or a test hold it?"),
        "{texts}"
    );
    let block = marked_block();
    assert!(
        block.contains("journeys: e2e tests.")
            && block.contains("agent-texts: an agent instruction.")
    );
    Ok(())
}
