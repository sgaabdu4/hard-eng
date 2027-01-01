use super::counted::{self, BUSY, Counted};
use super::ws::{Repo, git, program};
use super::{LIST, Tested, workspace};
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// A command that the guard lets through.
    Guard,
    Refusal,
    /// A command that the guard lets through after it asked Git for the base branch.
    GuardWithGit,
    /// A tool beside Git, as git-lfs is: Git runs it, never an alias.
    GuardTool,
    /// A name that no command of Git has, so its alias is read from the files of the settings: it pushes.
    GuardAlias,
    /// An alias of the clone that only reads.
    GuardReadAlias,
    Start,
    CleanEnd,
    NewFault,
    SameFault,
}

/// For each event the exact count of Git starts, and the most the processor time of the program itself in ticks of 10 ms.
/// A higher number makes every session slower, so it needs a reason.
const MOST: [(Event, usize, u64); 10] = [
    (Event::Refusal, 0, 10),
    (Event::GuardWithGit, 2, 10),
    (Event::Guard, 0, 10),
    (Event::GuardTool, 0, 10),
    (Event::GuardAlias, 0, 10),
    (Event::GuardReadAlias, 0, 10),
    (Event::Start, 7, 10),
    (Event::CleanEnd, 5, 10),
    (Event::NewFault, 40, 110),
    (Event::SameFault, 15, 12),
];

/// How often a new fault hashes the tree depends on which job ends first, so those Git starts have this limit of their own.
const MOST_HASHES: usize = 7;

/// What a hook says when its time is over.
const LATE: &str = "did not finish";

#[derive(Debug)]
struct Work {
    git: Vec<String>,
    ticks: u64,
    reply: Value,
}

/// A project whose Git starts are written to a file.
struct Watched {
    repo: Repo,
    counted: Counted,
}

impl Watched {
    fn hook_after(&self, first: &str) -> Result<Command, Box<dyn Error>> {
        self.counted.after(&program()?, first)
    }

    fn new(name: &str) -> Result<Watched, Box<dyn Error>> {
        let repo = workspace(name)?;
        let watch = repo.xdg.join("watch");
        let counted = Counted::new(watch.clone())?;
        let tool = watch.join("bin/git-tool");
        fs::write(&tool, "#!/bin/sh\n")?;
        fs::set_permissions(&tool, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        for (name, value) in [("lg", "push --force origin main"), ("st", "status")] {
            git(&repo.root, &["config", &format!("alias.{name}"), value])?;
        }
        Ok(Watched { repo, counted })
    }

    fn input(&self, event: Event) -> Value {
        let mut input = json!({
            "session_id": "session",
            "transcript_path": "/transcripts/abc123.jsonl",
            "cwd": self.repo.root,
        });
        let command = |command: &str| {
            json!({
                "hook_event_name": "PreToolUse",
                "tool_name": "Bash",
                "tool_input": { "command": command },
            })
        };
        let own = match event {
            Event::Guard => command("git status --short"),
            Event::GuardTool => command("git tool ls-files"),
            Event::GuardAlias => command("git lg"),
            Event::GuardReadAlias => command("git st"),
            Event::Refusal => command("git push --force origin main"),
            Event::GuardWithGit => command("git push --force origin topic"),
            Event::Start => json!({ "hook_event_name": "SessionStart", "source": "startup" }),
            Event::CleanEnd | Event::NewFault | Event::SameFault => json!({
                "hook_event_name": "Stop",
                "stop_hook_active": false,
                "last_assistant_message": "Done.",
                "background_tasks": [],
                "session_crons": [],
            }),
        };
        if let (Some(input), Value::Object(own)) = (input.as_object_mut(), own) {
            input.extend(own);
        }
        input
    }

    fn work(&self, event: Event, mut hook: Command) -> Result<Work, Box<dyn Error>> {
        hook.arg("hook")
            .current_dir(&self.repo.root)
            .env("XDG_DATA_HOME", &self.repo.xdg)
            .env_remove("CLAUDE_PROJECT_DIR");
        let done = self.counted.run(hook, &self.input(event).to_string())?;
        let said = done.out;
        assert_eq!(done.code, Some(0), "{said}");
        Ok(Work {
            git: done.git,
            ticks: done.ticks,
            reply: if said.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(&said)?
            },
        })
    }

    /// The work of an event, after a look that the hook did what the event is for.
    fn proved(&self, event: Event, hook: Command) -> Result<Work, Box<dyn Error>> {
        let work = self.work(event, hook)?;
        let reply = work.reply.to_string();
        let did = match event {
            // The guard says nothing here, and a hook that does nothing says the same. So it must also refuse.
            Event::Guard => {
                let refusal = self.work(Event::Refusal, program()?)?;
                work.reply == Value::Null && refusal.reply.to_string().contains("deny")
            }
            Event::Refusal => reply.contains("deny") && reply.contains("push"),
            Event::GuardTool | Event::GuardReadAlias => work.reply == Value::Null,
            Event::GuardAlias => reply.contains("deny") && reply.contains("main"),
            Event::GuardWithGit => work.reply == Value::Null && !work.git.is_empty(),
            Event::CleanEnd => {
                (work.reply == Value::Null || reply.contains("saw no change"))
                    && work.git.iter().any(|one| one.ends_with("write-tree"))
            }
            Event::Start => reply.contains("SessionStart") && !reply.contains("not known"),
            Event::NewFault => reply.contains("block") && reply.contains("list.ts format"),
            Event::SameFault => reply.contains("still fails") && reply.contains("list.ts format"),
        };
        if did {
            Ok(work)
        } else {
            Err(format!("{event:?} did not reach its work: {reply}").into())
        }
    }
}

/// One of the three Git starts that hash the tree.
fn hashes_tree(line: &str) -> bool {
    [" add -A -- .", " ls-files -v -z", " write-tree"]
        .iter()
        .any(|end| line.ends_with(end))
}

/// The Git starts of an event that are the same in each run.
fn steady(event: Event, work: &Work) -> Vec<String> {
    let is_left_out = |line: &str| event == Event::NewFault && hashes_tree(line);
    let lines = work.git.iter().filter(|line| !is_left_out(line));
    lines.cloned().collect()
}

fn slower(event: Event, work: &Work) -> Option<String> {
    let (_, git, ticks) = MOST.into_iter().find(|(of, ..)| *of == event)?;
    let hashes = work.git.iter().filter(|line| line.ends_with(" write-tree"));
    let hashes = hashes.count();
    if event == Event::NewFault && hashes > MOST_HASHES {
        return Some(format!(
            "{event:?} hashes the tree {hashes} times, and {MOST_HASHES} is the most"
        ));
    }
    let name = format!("{event:?}");
    counted::slower(&name, &steady(event, work), work.ticks, (git, ticks))
}

#[test]
fn each_hook_event_does_the_work_of_its_limit_and_equal_runs_count_the_same() -> Tested {
    let watched = Watched::new("hook-work")?;
    for (event, ..) in MOST {
        let again = |turn: usize| {
            if event == Event::NewFault {
                let line = format!("\nexport const   dirty{turn} = 1;\n");
                watched.repo.append(LIST, &line)?;
            }
            let work = watched.proved(event, program()?);
            // The hook ends a turn end by the clock. On a busy machine one more new state gets its own ten seconds.
            match work {
                Err(error) if event == Event::NewFault && error.to_string().contains(LATE) => {
                    let line = format!("\nexport const   late{turn} = 1;\n");
                    watched.repo.append(LIST, &line)?;
                    watched.proved(event, program()?)
                }
                work => work,
            }
        };
        let (first, second) = (again(1)?, again(2)?);
        assert_eq!(slower(event, &first), None);
        assert_eq!(slower(event, &second), None);
        let counts = [&first, &second].map(|work| steady(event, work).len());
        assert_eq!(counts[0], counts[1], "{first:?}\n{second:?}");
    }
    Ok(())
}

#[test]
fn one_more_git_start_or_slow_code_in_a_hook_is_refused_by_name() -> Tested {
    let watched = Watched::new("hook-work-planted")?;
    let work = watched.proved(
        Event::Start,
        watched.hook_after("git --version >/dev/null")?,
    )?;
    let said = slower(Event::Start, &work).unwrap_or_default();
    assert!(said.contains("Start starts Git 8 times, and 7"), "{said}");
    assert!(said.contains("\n--version\n"), "{said}");

    let work = watched.proved(Event::Guard, watched.hook_after(BUSY)?)?;
    let said = slower(Event::Guard, &work).unwrap_or_default();
    assert!(
        said.contains("processor time in the program itself"),
        "{said}"
    );
    Ok(())
}

#[test]
fn processor_time_of_a_tool_is_not_told_as_a_slower_hook() -> Tested {
    let watched = Watched::new("hook-work-tool")?;
    watched
        .counted
        .count_git(&format!("case \"$*\" in *write-tree) {BUSY} ;; esac"))?;
    watched.proved(Event::Start, program()?)?;
    let work = watched.proved(Event::CleanEnd, program()?)?;
    assert_eq!(slower(Event::CleanEnd, &work), None);
    Ok(())
}

#[test]
fn a_hook_that_stopped_early_gives_no_count() -> Tested {
    let watched = Watched::new("hook-work-early")?;
    let bun = watched.repo.xdg.join("hard-eng/tools/bun");
    watched.repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    fs::rename(&bun, watched.repo.xdg.join("bun-away"))?;
    watched.work(Event::SameFault, program()?)?;
    let early = watched.proved(Event::SameFault, program()?);
    let said = early
        .err()
        .map(|error| error.to_string())
        .unwrap_or_default();
    assert!(said.contains("did not reach its work"), "{said}");
    Ok(())
}

#[test]
fn a_guard_that_ends_at_once_gives_no_count() -> Tested {
    let watched = Watched::new("hook-work-silent")?;
    let silent = watched.proved(
        Event::Refusal,
        watched.hook_after("cat >/dev/null; exit 0")?,
    );
    let said = silent.err().map(|error| error.to_string());
    let said = said.unwrap_or_default();
    assert!(said.contains("Refusal did not reach its work"), "{said}");
    Ok(())
}

#[test]
fn a_new_fault_that_hashes_the_tree_once_more_is_refused() {
    let hashes = |times: usize| Work {
        git: vec!["-c a write-tree".to_owned(); times],
        ticks: 0,
        reply: Value::Null,
    };
    let said = |times| slower(Event::NewFault, &hashes(times)).unwrap_or_default();
    assert!(!said(MOST_HASHES).contains("hashes the tree"));
    assert!(said(MOST_HASHES + 1).contains("hashes the tree 8 times, and 7 is the most"));
}

#[test]
fn a_hook_that_starts_git_less_often_asks_for_the_lower_number() {
    let work = Work {
        git: Vec::new(),
        ticks: 0,
        reply: Value::Null,
    };
    let said = slower(Event::Start, &work).unwrap_or_default();
    assert!(said.contains("only 0 times now"), "{said}");
}
