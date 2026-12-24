use super::{LIST, Tested, workspace};
use crate::support::write;
use crate::ws::{Repo, program};
use hard_eng::git::shown;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Event {
    /// A command that the guard lets through.
    Guard,
    Refusal,
    /// A command that the guard lets through after it asked Git for the base branch.
    GuardWithGit,
    Start,
    CleanEnd,
    NewFault,
    SameFault,
}

/// For each event the exact count of Git starts, and the most the processor time of the program itself in ticks of 10 ms.
/// A higher number makes every session slower, so it needs a reason.
const MOST: [(Event, usize, u64); 7] = [
    (Event::Refusal, 0, 10),
    (Event::GuardWithGit, 2, 10),
    (Event::Guard, 0, 10),
    (Event::Start, 6, 10),
    (Event::CleanEnd, 5, 10),
    (Event::NewFault, 46, 80),
    (Event::SameFault, 11, 10),
];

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
    folder: PathBuf,
}

fn real_git() -> Result<PathBuf, Box<dyn Error>> {
    let path = std::env::var_os("PATH").ok_or("PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join("git"))
        .find(|file| file.is_file())
        .ok_or_else(|| "no git on PATH".into())
}

impl Watched {
    fn new(name: &str) -> Result<Watched, Box<dyn Error>> {
        let repo = workspace(name)?;
        let folder = repo.xdg.join("watch");
        let watched = Watched { repo, folder };
        watched.count_git("")?;
        Ok(watched)
    }

    fn script(&self, name: &str, body: &str) -> Result<Command, Box<dyn Error>> {
        write(&self.folder, name, &format!("#!/bin/sh\n{body}\n"))?;
        let path = self.folder.join(name);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(Command::new(path))
    }

    /// The hook, started by a script that does `first` in the same process.
    fn hook_after(&self, first: &str) -> Result<Command, Box<dyn Error>> {
        let real = program()?;
        let body = format!(
            "{first}\nexec '{}' \"$@\"",
            shown(real.get_program().as_ref())
        );
        let mut hook = self.script("hook", &body)?;
        for (name, value) in real.get_envs() {
            match value {
                Some(value) => hook.env(name, value),
                None => hook.env_remove(name),
            };
        }
        Ok(hook)
    }

    /// `first` runs in each Git start, before Git itself.
    fn count_git(&self, first: &str) -> Tested {
        let log = self.folder.join("log");
        let body = format!(
            "echo \"$*\" >> '{}' || exit 1\n{first}\nexec '{}' \"$@\"",
            shown(&log),
            shown(&real_git()?)
        );
        self.script("bin/git", &body)?;
        Ok(())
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
        let log = self.folder.join("log");
        write(&self.folder, "log", "")?;
        let path = std::env::var_os("PATH").ok_or("PATH")?;
        let folders = [self.folder.join("bin")]
            .into_iter()
            .chain(std::env::split_paths(&path));
        let mut child = hook
            .arg("hook")
            .current_dir(&self.repo.root)
            .env("PATH", std::env::join_paths(folders)?)
            .env("XDG_DATA_HOME", &self.repo.xdg)
            .env_remove("CLAUDE_PROJECT_DIR")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(self.input(event).to_string().as_bytes())?;
        drop(stdin);
        let mut said = String::new();
        child
            .stdout
            .take()
            .ok_or("stdout")?
            .read_to_string(&mut said)?;
        let ticks = own_ticks(child.id())?;
        assert_eq!(child.wait()?.code(), Some(0), "{said}");
        Ok(Work {
            git: fs::read_to_string(log)?.lines().map(Into::into).collect(),
            ticks,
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
            Event::GuardWithGit => work.reply == Value::Null && !work.git.is_empty(),
            Event::CleanEnd => {
                work.reply == Value::Null && work.git.iter().any(|one| one.ends_with("write-tree"))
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

/// The processor time of a process that ended and was not collected, without its children.
fn own_ticks(process: u32) -> Result<u64, Box<dyn Error>> {
    let start = Instant::now();
    loop {
        let stat = fs::read_to_string(format!("/proc/{process}/stat"))?;
        let (_, fields) = stat.rsplit_once(')').ok_or("stat")?;
        let fields: Vec<&str> = fields.split_whitespace().collect();
        if fields.first() == Some(&"Z") {
            let ticks = |at: usize| fields.get(at).ok_or("stat")?.parse().map_err(Box::from);
            let (user, system): (Result<u64, Box<dyn Error>>, _) = (ticks(11), ticks(12));
            return Ok(user? + system?);
        }
        if start.elapsed() > Duration::from_secs(60) {
            return Err("the hook closed its output and did not end".into());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn slower(event: Event, work: &Work) -> Option<String> {
    let (_, git, ticks) = MOST.into_iter().find(|(of, ..)| *of == event)?;
    if work.git.len() < git {
        return Some(format!(
            "{event:?} starts Git only {} times now. Write this number in MOST instead of {git}, so that it stays",
            work.git.len()
        ));
    }
    if work.git.len() > git {
        return Some(format!(
            "{event:?} starts Git {} times, and {git} is the most:\n{}",
            work.git.len(),
            work.git.join("\n")
        ));
    }
    (work.ticks > ticks).then(|| {
        format!(
            "{event:?} uses {} ms of processor time in the program itself, and {} is the most",
            work.ticks * 10,
            ticks * 10
        )
    })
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
        assert_eq!(first.git.len(), second.git.len(), "{first:?}\n{second:?}");
    }
    Ok(())
}

/// About a third of a second of processor time, by the shell itself.
const BUSY: &str = "at=0; while [ $at -lt 300000 ]; do at=$((at+1)); done;";

#[test]
fn one_more_git_start_or_slow_code_in_a_hook_is_refused_by_name() -> Tested {
    let watched = Watched::new("hook-work-planted")?;
    let work = watched.proved(
        Event::Start,
        watched.hook_after("git --version >/dev/null")?,
    )?;
    let said = slower(Event::Start, &work).unwrap_or_default();
    assert!(said.contains("Start starts Git 7 times, and 6"), "{said}");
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
    watched.count_git(&format!("case \"$*\" in *write-tree) {BUSY} ;; esac"))?;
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
fn a_hook_that_starts_git_less_often_asks_for_the_lower_number() {
    let work = Work {
        git: Vec::new(),
        ticks: 0,
        reply: Value::Null,
    };
    let said = slower(Event::Start, &work).unwrap_or_default();
    assert!(said.contains("only 0 times now"), "{said}");
}
