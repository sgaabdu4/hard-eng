mod scratch;
mod support;
mod walked;
mod ws;

use hard_eng::blocked::{Blocked, Cause, Kind};
use hard_eng::record::Outcome;
use scratch::scratch;
use serde_json::{Value, json};
use std::error::Error;
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use support::write;
use ws::command::{SCANNERS, link_tools};
use ws::{Repo, git, program, ready, text};

type Tested = Result<(), Box<dyn Error>>;

const LIST: &str = "packages/shared/src/list.ts";
const START: &str = "Hard Eng: the base branch is `main`.";
const NONE: &str =
    "hard-eng blocked: no record of a stop on the branch `work`. This is no pass of any check.\n";
const NO_QUOTA: &str = "blocked: review: provider claude has no quota left\n";
const APP_STEP: &str = "next: the agent app waits, or chooses another approved provider\n";

#[derive(Debug, PartialEq)]
struct Said {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Said {
    fn refuses(&self, parts: &[&str]) {
        assert_eq!(self.code, Some(2), "{self:?}");
        assert_eq!(self.out, "", "{self:?}");
        for part in parts {
            assert!(self.err.contains(part), "{part:?} is not in {self:?}");
        }
        assert!(self.err.contains("Next step: "), "{self:?}");
    }

    fn holds(&self, code: i32, parts: &[&str]) {
        assert_eq!(self.code, Some(code), "{self:?}");
        assert_eq!(self.err, "", "{self:?}");
        for part in parts {
            assert!(self.out.contains(part), "{part:?} is not in {self:?}");
        }
    }

    /// One line starts so and names these jobs. Later jobs may stand there too.
    fn lists(&self, start: &str, jobs: &[&str]) {
        let line = self.out.lines().find_map(|line| line.strip_prefix(start));
        let named: Vec<&str> = line.unwrap_or_default().split(", ").collect();
        for job in jobs {
            assert!(named.contains(job), "{start}{job} is not in {self:?}");
        }
    }

    fn lacks(&self, part: &str) {
        let is_there = self.out.contains(part) || self.err.contains(part);
        assert!(!is_there, "{part:?} is in {self:?}");
    }
}

/// Jobs that `check` runs in the workspace of packages, and those that only `verify` runs.
const QUICK: [&str; 6] = [
    "js-format",
    "js-lint",
    "switch-offs-added",
    "own-rules",
    "js-types",
    "secrets",
];
const SLOW: [&str; 2] = ["js-test", "changed-lines-covered"];

struct Lab {
    repo: Repo,
    root: PathBuf,
    data: PathBuf,
    env: Vec<(&'static str, String)>,
}

impl Lab {
    /// `main` with one commit, and the branch `work` with a changed text file.
    fn new(name: &str) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?;
        let root = top.join("project");
        write(&root, "note.txt", "one\n")?;
        git(&root, &["init", "-q", "-b", "main"])?;
        let lab = Lab::begin(Repo {
            root,
            records: top.join("records"),
            xdg: top.join("data"),
            base: "main".into(),
        })?;
        lab.commit("note.txt", "one\ntwo\n")?;
        Ok(lab)
    }

    /// A workspace with packages, with a new export on the branch `work`.
    fn packages(name: &str) -> Result<Lab, Box<dyn Error>> {
        let repo = ready(name)?;
        git(&repo.root, &["branch", "-M", "main"])?;
        let lab = Lab::begin(repo)?;
        lab.repo.append(LIST, "\nexport const extra = 1;\n")?;
        git(&lab.root, &["commit", "-q", "-a", "-m", "extra"])?;
        Ok(lab)
    }

    fn begin(repo: Repo) -> Result<Lab, Box<dyn Error>> {
        let lab = Lab {
            root: repo.root.clone(),
            data: repo.xdg.clone(),
            env: Vec::new(),
            repo,
        };
        lab.install()?;
        Ok(lab)
    }

    fn install(&self) -> Tested {
        write(&self.root, "AGENTS.md", &hard_eng::install::marked_block())?;
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", "install"])?;
        git(
            &self.root,
            &["update-ref", "refs/remotes/origin/main", "HEAD"],
        )?;
        let head = "refs/remotes/origin/HEAD";
        git(
            &self.root,
            &["symbolic-ref", head, "refs/remotes/origin/main"],
        )?;
        git(&self.root, &["switch", "-q", "-c", "work"])?;
        link_tools(&self.data.join("hard-eng/tools"))?;
        let scanner = Path::new(SCANNERS.1).join("kingfisher");
        let rules = hard_eng::secrets::rules_folder(&self.data.join("hard-eng"), &scanner);
        write(&rules, "rules.vscdb", "")
    }

    fn commit(&self, file: &str, text: &str) -> Tested {
        write(&self.root, file, text)?;
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", file])?;
        Ok(())
    }

    /// Prints the brief for a commit that a remote has, so its checks were judged before the push.
    fn asks(&self) -> Result<Said, Box<dyn Error>> {
        let name = "refs/remotes/origin/asked";
        git(&self.root, &["update-ref", name, "HEAD"])?;
        self.start(&["review", "--base", "main"])
    }

    fn head(&self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["rev-parse", "HEAD"])
    }

    fn base(&self) -> Result<String, Box<dyn Error>> {
        git(&self.root, &["rev-parse", "main"])
    }

    fn start(&self, words: &[&str]) -> Result<Said, Box<dyn Error>> {
        self.start_in(&self.root, words)
    }

    fn start_in(&self, folder: &Path, words: &[&str]) -> Result<Said, Box<dyn Error>> {
        let out = program()?
            .args(words)
            .env("XDG_DATA_HOME", &self.data)
            .envs(self.env.iter().map(|(name, value)| (name, value)))
            .current_dir(folder)
            .output()?;
        Ok(Said {
            code: out.status.code(),
            out: text(&out.stdout),
            err: text(&out.stderr),
        })
    }

    fn blocked(&self, more: &[&str]) -> Result<Said, Box<dyn Error>> {
        self.start(&[&["blocked"], more].concat())
    }

    fn stop(&self, job: &str, cause: &str, provider: Option<&str>) -> Result<Said, Box<dyn Error>> {
        let mut words = vec!["--base", "main", "--job", job, "--cause", cause];
        words.extend(provider.into_iter().flat_map(|name| ["--provider", name]));
        self.blocked(&words)
    }

    fn passes(&self, command: &str) -> Tested {
        let said = self.start(&[command, "--base", "main"])?;
        assert_eq!(said.code, Some(0), "{said:?}");
        Ok(())
    }

    /// The context line that a new session gets, whole.
    fn session(&self, id: &str) -> Result<String, Box<dyn Error>> {
        let input = json!({
            "session_id": id, "transcript_path": "/transcripts/a.jsonl", "cwd": self.root,
            "hook_event_name": "SessionStart", "source": "startup",
        });
        let mut child = program()?
            .arg("hook")
            .env("XDG_DATA_HOME", &self.data)
            .env("CLAUDE_PROJECT_DIR", &self.root)
            .current_dir(&self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("stdin")?;
        stdin.write_all(input.to_string().as_bytes())?;
        drop(stdin);
        let out = child.wait_with_output()?;
        let reply: Value = serde_json::from_slice(&out.stdout)?;
        let line = reply["hookSpecificOutput"]["additionalContext"].as_str();
        let line = line.ok_or("no context")?.to_owned();
        assert_eq!(line.lines().count(), 1, "{line}");
        Ok(line)
    }

    /// `main` gets one more commit, and the branch `work` stays as it is.
    fn main_moves(&self) -> Tested {
        git(&self.root, &["switch", "-q", "main"])?;
        self.commit("other.txt", "other\n")?;
        git(&self.root, &["switch", "-q", "work"])?;
        Ok(())
    }

    /// The name `side` for a commit after `main` that nothing else names.
    fn side(&self) -> Result<String, Box<dyn Error>> {
        let made = ["commit-tree", "main^{tree}", "-p", "main", "-m", "side"];
        let side = git(&self.root, &made)?;
        git(&self.root, &["branch", "side", &side])?;
        Ok(side)
    }

    fn checks(&self, base: &str) -> Tested {
        let said = self.start(&["check", "--base", base])?;
        assert_eq!(said.code, Some(0), "{said:?}");
        Ok(())
    }

    /// Changes the stored record, and gives it the digest that fits.
    fn rewrite(&self, change: impl Fn(&str) -> String) -> Tested {
        let file = self.stored()?.ok_or("nothing is stored")?;
        let whole = fs::read_to_string(&file)?;
        let (_, record) = whole.split_once(",\"record\":").ok_or("no record")?;
        let old = record.strip_suffix('}').ok_or("no end")?;
        let record = change(old);
        assert_ne!(record, old, "the change does nothing");
        let digest = hard_eng::tools::sha256_hex(record.as_bytes());
        let sealed = format!("{{\"digest\":\"{digest}\",\"record\":{record}}}");
        Ok(fs::write(file, sealed)?)
    }

    fn answer(&self, findings: &Value) -> Result<Said, Box<dyn Error>> {
        let diff = format!("{}..{}", self.base()?, self.head()?);
        // Another brief would change what is stored about the asked review.
        let mark = hard_eng::tools::sha256_hex(format!("end of {diff}").as_bytes());
        let end: String = mark.chars().take(12).collect();
        let file = self.data.join("reply.json");
        let walked = walked::line(&self.root, &diff)?.ok_or("no changed line")?;
        fs::write(
            &file,
            json!({ "diff": diff, "end": end, "findings": findings, "checked": [walked] })
                .to_string(),
        )?;
        let file = hard_eng::git::path_text(&file)?;
        self.start(&["review", "--base", "main", "--reply", file])
    }

    /// The one stored file of the stops of the branch.
    fn stored(&self) -> Result<Option<PathBuf>, Box<dyn Error>> {
        let folder = self.data.join("hard-eng/blocked");
        let mut found = Vec::new();
        for project in fs::read_dir(folder).into_iter().flatten() {
            for file in fs::read_dir(project?.path())? {
                let path = file?.path();
                if path.extension().is_some_and(|end| end == "json") {
                    found.push(path);
                }
            }
        }
        assert!(found.len() < 2, "{found:?}");
        Ok(found.pop())
    }

    fn record(&self) -> Result<hard_eng::blocked::Facts, Box<dyn Error>> {
        let file = self.stored()?.ok_or("nothing is stored")?;
        let whole: Value = serde_json::from_str(&fs::read_to_string(file)?)?;
        let stop = whole["record"]["stops"][""].as_str().ok_or("no stop")?;
        Ok(Blocked::from_json(stop)?.facts().clone())
    }
}

#[test]
fn a_used_up_provider_is_written_and_a_later_session_is_told() -> Tested {
    let lab = Lab::new("blocked-quota")?;
    lab.passes("check")?;
    let written = lab.stop("review", "quota", Some("claude"))?;
    let told = format!("{NO_QUOTA}done: switch-offs-added, secrets\nwaits: review\n{APP_STEP}");
    let first = format!("hard-eng blocked: written for the branch `work`\n{told}");
    assert_eq!(
        written,
        Said {
            code: Some(0),
            out: first,
            err: String::new()
        }
    );
    assert_eq!(
        lab.blocked(&[])?,
        Said {
            code: Some(1),
            out: told,
            err: String::new()
        }
    );
    let facts = lab.record()?;
    assert_eq!(facts.tree, git(&lab.root, &["rev-parse", "HEAD^{tree}"])?);
    assert_eq!(facts.base, lab.base()?);
    let line = lab.session("next")?;
    assert!(line.starts_with(START), "{line}");
    assert!(
        line.contains("review: provider claude has no quota left"),
        "{line}"
    );
    assert!(line.contains("`hard-eng blocked --root "), "{line}");
    Ok(())
}

#[test]
fn each_cause_has_its_own_state_and_step() -> Tested {
    let lab = Lab::new("blocked-causes")?;
    let models = [
        ("quota", Kind::Quota, "next: the agent app waits"),
        ("sign-in", Kind::SignIn, "next: a person signs in"),
        ("connection", Kind::Connection, "next: the agent app waits"),
        ("time-out", Kind::TimeOut, "next: the agent app waits"),
        ("silence", Kind::Silence, "next: the agent app waits"),
    ];
    let mut seen = Vec::new();
    for (word, kind, step) in models {
        lab.stop("review", word, Some("claude"))?.holds(0, &[step]);
        let cause = Cause::Model {
            job: "review".into(),
            provider: "claude".into(),
            kind,
        };
        assert_eq!(
            lab.record()?.causes,
            [cause],
            "the last stop of a provider counts"
        );
        let told = lab.blocked(&[])?;
        told.holds(1, &[step]);
        assert!(!seen.contains(&told.out), "{word} looks like another cause");
        seen.push(told.out);
    }
    Ok(())
}

#[test]
fn a_stopped_runner_holds_back_its_job_and_what_needs_it_until_it_passes() -> Tested {
    let lab = Lab::packages("blocked-runner")?;
    lab.passes("check")?;
    let base = lab.base()?;
    let written = lab.stop("js-test", "runner-stopped", None)?;
    written.holds(
        0,
        &[
            "blocked: js-test: its runner stopped\n",
            "can run now: review\n",
            "next: a person starts the runner\n",
        ],
    );
    written.lists("done: ", &QUICK);
    written.lists("waits: ", &SLOW);
    written.holds(0, &[&format!("`hard-eng review --base {base}`")]);
    lab.stop("review", "sign-in", Some("claude"))?;
    assert_eq!(
        lab.record()?.causes.len(),
        2,
        "both stops hold for one tree"
    );
    let told = lab.blocked(&[])?;
    told.holds(
        1,
        &[
            "blocked: js-test: its runner stopped\nblocked: review: provider claude is not signed in\n",
            "next: a person starts the runner\nnext: a person signs in to provider claude\n",
        ],
    );
    told.lists("waits: ", &["js-test", "changed-lines-covered", "review"]);
    let verified = lab.start(&["verify", "--base", "main"])?;
    assert_eq!(verified.code, Some(0), "{verified:?}");
    let told = lab.blocked(&[])?;
    told.holds(1, &["waits: review\n"]);
    told.lists("done: ", &SLOW);
    told.lacks("its runner stopped");
    let records = lab.data.join("hard-eng/records").join(lab.record()?.tree);
    fs::remove_dir_all(records.join("js-test.coverage"))?;
    let told = lab.blocked(&[])?;
    told.holds(1, &["can run now: changed-lines-covered"]);
    told.lists("done: ", &["js-test"]);
    Ok(())
}

#[test]
fn two_stopped_runners_stand_in_one_record_with_the_settings_of_the_base() -> Tested {
    let lab = Lab::new("blocked-second")?;
    let settings = "{\"schema_version\":1,\"deploy_units\":[]}";
    lab.stop("secrets", "runner-stopped", None)?;
    let none = lab.record()?.settings;
    let second = lab.stop("switch-offs-added", "runner-stopped", None)?;
    second.holds(
        0,
        &[
            "blocked: secrets: its runner stopped\nblocked: switch-offs-added: its runner stopped\n",
            "waits: switch-offs-added, secrets\n",
        ],
    );
    lab.commit("hard-eng.json", settings)?;
    lab.stop("secrets", "runner-stopped", None)?;
    assert_eq!(lab.record()?.settings, none, "the base has no such file");
    lab.commit("note.txt", "one\nfour\n")?;
    let base = ["blocked", "--base", "work~1", "--job", "secrets"];
    lab.start(&[&base[..], &["--cause", "runner-stopped"]].concat())?
        .holds(0, &["waits: secrets\n"]);
    let digest = hard_eng::tools::sha256_hex(settings.as_bytes());
    assert_eq!(lab.record()?.settings, digest);
    write(&lab.root, "package.json", "{\"workspaces\": 5}")?;
    lab.stop("review", "quota", Some("claude"))?
        .refuses(&["no package was found"]);
    Ok(())
}

#[test]
fn a_stopped_runner_is_told_until_its_own_job_passes_whatever_stopped_after_it() -> Tested {
    let lab = Lab::packages("blocked-two-runners")?;
    lab.stop("js-test", "runner-stopped", None)?;
    lab.stop("js-lint", "runner-stopped", None)?;
    lab.passes("check")?;
    let told = lab.blocked(&[])?;
    told.holds(1, &["blocked: js-test: its runner stopped\n"]);
    told.lists("waits: ", &SLOW);
    told.lacks("blocked: js-lint");
    let verified = lab.start(&["verify", "--base", "main"])?;
    assert_eq!(verified.code, Some(0), "{verified:?}");
    lab.blocked(&[])?.holds(0, &[NONE]);
    Ok(())
}

#[test]
fn another_base_never_ends_a_stop() -> Tested {
    let lab = Lab::new("blocked-other-base")?;
    lab.commit("note.txt", "one\ntwo\nthree\n")?;
    let checked = lab.start(&["check", "--base", "work~1"])?;
    assert_eq!(checked.code, Some(0), "{checked:?}");
    lab.stop("secrets", "runner-stopped", None)?;
    lab.blocked(&["--base", "work~1"])?
        .holds(2, &["old: secrets: its runner stopped\n"]);
    lab.blocked(&[])?
        .holds(1, &["blocked: secrets: its runner stopped\n"]);
    lab.main_moves()?;
    lab.blocked(&["--base", "work~1"])?
        .holds(2, &["old: secrets: its runner stopped\n"]);
    lab.blocked(&[])?
        .holds(1, &["blocked: secrets: its runner stopped\n"]);
    let no_change = lab.blocked(&["--base", "work"])?;
    no_change.holds(2, &["old: secrets: its runner stopped\n"]);
    no_change.lacks("--job secrets");
    Ok(())
}

#[test]
fn a_job_that_passed_over_the_named_base_is_no_step_to_record_again() -> Tested {
    let lab = Lab::new("blocked-held")?;
    lab.commit("note.txt", "one\ntwo\nthree\n")?;
    lab.stop("secrets", "runner-stopped", None)?;
    lab.stop("review", "quota", Some("claude"))?;
    lab.checks("work~1")?;
    // A check over another base takes no pass of this one away (#2096).
    lab.checks("main")?;
    let told = lab.blocked(&["--base", "work~1"])?;
    told.holds(
        2,
        &[
            "still holds: switch-offs-added, secrets\n",
            "next: when the stop is still there, run `hard-eng blocked --base 'work~1' --job review ",
        ],
    );
    told.lacks("--job secrets");
    Ok(())
}

#[test]
fn a_pass_over_the_main_of_now_ends_a_stop_after_main_moved() -> Tested {
    for (name, is_rebased, more) in [
        ("blocked-moved", false, &[][..]),
        ("blocked-moved-named", false, &["--base", "main"][..]),
        ("blocked-rebased", true, &[][..]),
    ] {
        let lab = Lab::new(name)?;
        lab.stop("secrets", "runner-stopped", None)?;
        lab.main_moves()?;
        if is_rebased {
            git(&lab.root, &["rebase", "-q", "main"])?;
            lab.blocked(more)?
                .holds(2, &["old: secrets: its runner stopped\n"]);
        } else {
            lab.blocked(more)?
                .holds(1, &["blocked: secrets: its runner stopped\n"]);
        }
        lab.checks("main")?;
        lab.blocked(more)?.holds(0, &[NONE]);
        assert_eq!(lab.stored()?, None);
    }
    Ok(())
}

#[test]
fn a_pass_over_the_base_commit_of_the_record_ends_a_stop_after_main_moved() -> Tested {
    let lab = Lab::new("blocked-first-base")?;
    let base = lab.base()?;
    lab.stop("secrets", "runner-stopped", None)?;
    lab.main_moves()?;
    lab.checks(&base)?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    Ok(())
}

#[test]
fn a_base_commit_that_is_gone_is_told_in_words_and_another_base_ends_the_stop() -> Tested {
    let lab = Lab::new("blocked-gone")?;
    let side = lab.side()?;
    let stop = ["--job", "secrets", "--cause", "runner-stopped"];
    lab.blocked(&[&["--base", "side"][..], &stop].concat())?
        .holds(0, &["written"]);
    git(&lab.root, &["branch", "-f", "side", "main"])?;
    git(&lab.root, &["reflog", "expire", "--expire=now", "--all"])?;
    git(&lab.root, &["prune", "--expire=now"])?;
    assert!(git(&lab.root, &["cat-file", "-e", &side]).is_err());
    lab.blocked(&[])?
        .holds(1, &["blocked: secrets: its runner stopped\n"]);
    git(&lab.root, &["branch", "-D", "side"])?;
    let told = lab.blocked(&[])?;
    told.refuses(&[
        &format!("the base commit {side} of the stored stop is gone"),
        "`hard-eng blocked --base <commit>`",
    ]);
    told.lacks("rev-parse");
    let wrong = lab.blocked(&["--base", "side"])?;
    wrong.refuses(&["--base side names no commit here"]);
    wrong.lacks("rev-parse");
    lab.blocked(&["--base", "main"])?
        .holds(2, &["old: secrets: its runner stopped\n"]);
    lab.checks("main")?;
    lab.blocked(&["--base", "main"])?.holds(0, &[NONE]);
    assert_eq!(lab.stored()?, None);
    Ok(())
}

#[test]
fn a_new_stop_joins_that_of_the_same_word_and_drops_a_cause_that_passed() -> Tested {
    let lab = Lab::new("blocked-same-word")?;
    lab.stop("secrets", "runner-stopped", None)?;
    lab.main_moves()?;
    lab.stop("review", "quota", Some("claude"))?.holds(
        0,
        &["blocked: secrets: its runner stopped\nblocked: review: "],
    );
    assert_eq!(lab.record()?.base, lab.base()?);

    lab.checks("main")?;
    let next = lab.stop("review", "silence", Some("claude"))?;
    next.lacks("runner stopped");
    assert_eq!(lab.record()?.causes.len(), 1);
    lab.blocked(&[])?.holds(1, &["gave no answer"]);
    Ok(())
}

#[test]
fn a_stop_of_other_files_does_not_join() -> Tested {
    let lab = Lab::new("blocked-other-files")?;
    lab.stop("secrets", "runner-stopped", None)?;
    fs::write(lab.root.join("other.txt"), "one more\n")?;
    let next = lab.stop("review", "quota", Some("claude"))?;
    next.lacks("runner stopped");
    assert_eq!(lab.record()?.causes.len(), 1);
    Ok(())
}

#[test]
fn two_spellings_of_one_commit_join_and_the_name_stays() -> Tested {
    for (name, is_name_first) in [("blocked-name-first", true), ("blocked-id-first", false)] {
        let lab = Lab::new(name)?;
        let id = lab.base()?;
        let short = id.get(..12).ok_or("a short id")?;
        let bases = if is_name_first {
            ["main", &id, short]
        } else {
            [short, &id, "main"]
        };
        for (base, job) in bases
            .into_iter()
            .zip(["secrets", "switch-offs-added", "review"])
        {
            let words = ["--base", base, "--job", job, "--cause", "runner-stopped"];
            lab.blocked(&words)?.holds(0, &["written"]);
        }
        assert_eq!(lab.record()?.causes.len(), 3);
        lab.main_moves()?;
        lab.checks("main")?;
        let told = lab.blocked(&[])?;
        told.holds(1, &["blocked: review: its runner stopped\n"]);
        told.lacks("blocked: secrets");
    }
    Ok(())
}

#[test]
fn a_record_with_no_word_is_read_and_is_judged_over_its_base_commit() -> Tested {
    let lab = Lab::new("blocked-no-word")?;
    let base = lab.base()?;
    lab.stop("secrets", "runner-stopped", None)?;
    lab.rewrite(|record| record.replace(",\"words\":{\"\":\"main\"}", ""))?;
    lab.main_moves()?;
    lab.checks("main")?;
    lab.blocked(&[])?
        .holds(1, &["blocked: secrets: its runner stopped\n"]);
    lab.checks(&base)?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    Ok(())
}

#[test]
fn a_stop_of_a_job_that_the_files_have_no_more_is_over() -> Tested {
    let lab = Lab::packages("blocked-no-job")?;
    lab.stop("js-lint", "runner-stopped", None)?;
    lab.stop("review", "quota", Some("claude"))?;
    git(&lab.root, &["checkout", "-q", "main", "--", LIST])?;
    lab.commit("note.txt", "a note\n")?;
    let told = lab.blocked(&[])?;
    told.holds(2, &["old: review: provider claude has no quota left\n"]);
    told.lacks("js-lint");
    lab.stop("review", "quota", Some("claude"))?;
    git(&lab.root, &["branch", "-f", "main", "work"])?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    assert_eq!(lab.stored()?, None);
    Ok(())
}

#[test]
fn a_job_that_only_the_base_commit_of_the_record_lacks_is_not_over() -> Tested {
    let lab = Lab::packages("blocked-main-back")?;
    let first = lab.base()?;
    git(&lab.root, &["branch", "-f", "main", "work"])?;
    lab.repo.append(LIST, "\nexport const more = 2;\n")?;
    lab.commit("note.txt", "a note\n")?;
    lab.stop("js-lint", "runner-stopped", None)?
        .holds(0, &["written"]);
    git(&lab.root, &["checkout", "-q", "main", "--", LIST])?;
    lab.commit("note.txt", "another note\n")?;
    git(&lab.root, &["branch", "-f", "main", &first])?;
    lab.blocked(&[])?
        .holds(2, &["old: js-lint: its runner stopped\n"]);
    git(&lab.root, &["branch", "-f", "main", "work~2"])?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    Ok(())
}

#[test]
fn a_job_name_that_the_program_has_no_more_stops_no_new_stop() -> Tested {
    let lab = Lab::new("blocked-renamed-job")?;
    let rename = |record: &str| record.replace("secrets", "secrets-old");
    lab.stop("secrets", "runner-stopped", None)?;
    lab.rewrite(rename)?;
    let next = lab.stop("review", "quota", Some("claude"))?;
    next.holds(0, &[NO_QUOTA]);
    next.lacks("secrets-old");
    lab.stop("secrets", "runner-stopped", None)?;
    lab.rewrite(rename)?;
    let told = lab.blocked(&[])?;
    told.holds(1, &[NO_QUOTA, "can run now: switch-offs-added, secrets\n"]);
    told.lacks("secrets-old");
    Ok(())
}

#[test]
fn a_clean_reply_for_the_same_commit_on_another_branch_is_an_answer() -> Tested {
    let lab = Lab::new("blocked-twin")?;
    lab.asks()?;
    lab.blocked(&[])?.holds(2, &["no answer yet"]);
    git(&lab.root, &["switch", "-q", "-c", "twin"])?;
    assert_eq!(lab.answer(&json!([]))?.code, Some(0));
    git(&lab.root, &["switch", "-q", "work"])?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    assert_eq!(lab.session("twin")?, START);
    Ok(())
}

#[test]
fn an_old_record_gives_its_next_step_with_the_word_of_the_base() -> Tested {
    let lab = Lab::new("blocked-word-step")?;
    lab.stop("secrets", "runner-stopped", None)?;
    lab.commit("note.txt", "one\nsix\n")?;
    lab.blocked(&[])?.holds(
        2,
        &["next: when the stop is still there, run `hard-eng blocked --base main --job secrets --cause runner-stopped`\n"],
    );
    Ok(())
}

#[test]
fn the_brief_names_the_asked_base_so_a_stop_joins_that_of_the_branch() -> Tested {
    let lab = Lab::new("blocked-behind")?;
    git(&lab.root, &["switch", "-q", "main"])?;
    lab.commit("other.txt", "other\n")?;
    git(&lab.root, &["switch", "-q", "work"])?;
    lab.stop("secrets", "runner-stopped", None)?;
    let brief = lab.asks()?;
    let (_, command) = brief
        .out
        .split_once("`hard-eng blocked ")
        .ok_or("no command")?;
    assert!(
        command.starts_with("--base main --job review "),
        "{command}"
    );
    let command = command
        .split('`')
        .next()
        .unwrap_or_default()
        .replace("<cause>", "quota")
        .replace("<name>", "claude");
    lab.blocked(&command.split(' ').collect::<Vec<_>>())?.holds(
        0,
        &[
            "blocked: secrets: its runner stopped\n",
            NO_QUOTA,
            "waits: secrets, review\n",
        ],
    );
    Ok(())
}

#[test]
fn an_asked_review_of_an_older_commit_asks_for_a_new_brief() -> Tested {
    let lab = Lab::new("blocked-newer")?;
    lab.asks()?;
    let read = lab.head()?;
    lab.commit("note.txt", "one\nfive\n")?;
    let told = lab.blocked(&[])?;
    let head = lab.head()?;
    told.holds(
        2,
        &[
            &format!("no answer yet: the review of {read} was asked at "),
            &format!("The branch is at {head} now, so a reply for {read} counts no more.\n"),
            "to a separate reviewer session\n",
        ],
    );
    told.lacks("--reply");
    Ok(())
}

#[test]
fn a_job_whose_runner_stopped_and_that_passes_later_ends_the_stop() -> Tested {
    let lab = Lab::new("blocked-over")?;
    lab.stop("secrets", "runner-stopped", None)?.holds(
        0,
        &[
            "waits: secrets\n",
            "can run now: switch-offs-added, review\n",
        ],
    );
    lab.blocked(&[])?.holds(1, &["waits: secrets\n"]);
    lab.passes("check")?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    assert_eq!(lab.stored()?, None);
    assert_eq!(lab.session("next")?, START);
    lab.stop("secrets", "runner-stopped", None)?
        .refuses(&["secrets", "has passed for these files"]);
    Ok(())
}

#[test]
fn a_name_that_is_not_known_is_refused_with_the_list_and_stores_nothing() -> Tested {
    let lab = Lab::new("blocked-names")?;
    lab.stop("review", "quota", Some("other"))?
        .refuses(&["\"other\"", "claude"]);
    lab.stop("docs", "runner-stopped", None)?
        .refuses(&["\"docs\"", "switch-offs-added, secrets, review"]);
    lab.stop("secrets", "quota", Some("claude"))?
        .refuses(&["secrets", "starts no model"]);
    lab.stop("review", "tired", Some("claude"))?.refuses(&[
        "\"tired\"",
        "quota, sign-in, connection, time-out, silence, runner-stopped",
    ]);
    let planted = "{\"schema_version\":1,\"deploy_units\":[],\"providers\":[\"other\"]}";
    write(&lab.root, "hard-eng.json", planted)?;
    lab.stop("review", "quota", Some("other"))?
        .refuses(&["\"other\"", "claude"]);
    for words in [
        &[
            "--job",
            "review",
            "--cause",
            "quota",
            "--provider",
            "claude",
        ][..],
        &["--base", "main", "--job", "review"][..],
        &["--base", "main", "--job", "review", "--cause", "quota"][..],
        &[
            "--base",
            "main",
            "--job",
            "secrets",
            "--cause",
            "runner-stopped",
            "--provider",
            "claude",
        ][..],
        &["--base", "main", "--base", "main"][..],
        &["--all"][..],
        &["--base"][..],
    ] {
        let said = lab.blocked(words)?;
        assert_eq!(said.code, Some(2), "{words:?} {said:?}");
        assert!(said.err.starts_with("usage: hard-eng blocked "), "{said:?}");
    }
    assert_eq!(lab.stored()?, None);
    git(&lab.root, &["switch", "-q", "main"])?;
    fs::remove_file(lab.root.join("hard-eng.json"))?;
    lab.stop("review", "quota", Some("claude"))?
        .refuses(&["no file changed"]);
    git(&lab.root, &["switch", "-q", "--detach"])?;
    lab.stop("review", "quota", Some("claude"))?
        .refuses(&["HEAD is detached"]);
    lab.blocked(&[])?.refuses(&["HEAD is detached"]);
    assert_eq!(lab.stored()?, None);
    Ok(())
}

#[test]
fn a_record_of_other_files_is_told_as_old_with_what_still_holds() -> Tested {
    let lab = Lab::packages("blocked-old")?;
    lab.passes("check")?;
    let verified = lab.start(&["verify", "--base", "main"])?;
    assert_eq!(verified.code, Some(0), "{verified:?}");
    lab.stop("review", "quota", Some("claude"))?;
    let facts = lab.record()?;
    for job in QUICK.iter().chain(&SLOW) {
        assert!(facts.done.iter().any(|done| done.job == *job), "{facts:?}");
    }
    let tree = facts.tree;
    let moved = ["commit-tree", "main^{tree}", "-p", "main", "-m", "moved"];
    let moved = git(&lab.root, &moved)?;
    let told = lab.blocked(&["--base", &moved])?;
    told.lacks("blocked: ");
    told.holds(
        2,
        &[
            "old: review: provider claude has no quota left\n",
            "run again: review\n",
        ],
    );
    told.lists("still holds: ", &QUICK);
    told.lists("still holds: ", &SLOW);
    let records = lab.data.join("hard-eng/records").join(&tree);
    fs::remove_file(records.join("js-test.json"))?;
    let told = lab.blocked(&["--base", &moved])?;
    told.holds(2, &[]);
    told.lists("still holds: ", &QUICK);
    told.lists(
        "run again: ",
        &["js-test", "changed-lines-covered", "review"],
    );
    write(&lab.root, "note.txt", "new\n")?;
    let told = lab.blocked(&[])?;
    told.holds(
        2,
        &[
            "old: review: provider claude has no quota left\n",
            &format!("for the tree {tree} "),
            "next: run `hard-eng check --base ",
        ],
    );
    told.lists("run again: ", &QUICK);
    told.lists(
        "run again: ",
        &["js-test", "changed-lines-covered", "review"],
    );
    told.lacks("blocked: ");
    told.lacks("still holds: ");
    lab.stop("review", "sign-in", Some("claude"))?;
    let facts = lab.record()?;
    assert_ne!(facts.tree, tree);
    assert_eq!(facts.causes.len(), 1, "a new tree starts a new record");
    lab.commit("note.txt", "new\n")?;
    lab.blocked(&[])?.holds(1, &["is not signed in"]);
    let moved = lab.blocked(&["--base", "work~1"])?;
    moved.holds(2, &["old: review: provider claude is not signed in\n"]);
    moved.lacks("blocked: ");
    Ok(())
}

#[test]
fn a_recorded_reply_ends_the_stop_of_the_review_and_leaves_the_other() -> Tested {
    let lab = Lab::new("blocked-reply")?;
    lab.stop("review", "silence", Some("claude"))?;
    let refused = lab.start(&["review", "--base", "main", "--reply", "/absent/reply.json"])?;
    assert_eq!(refused.code, Some(1));
    lab.blocked(&[])?.holds(1, &["gave no answer"]);
    let said = lab.answer(&json!([]))?;
    assert_eq!(said.code, Some(0), "{said:?}");
    lab.blocked(&[])?.holds(0, &[NONE]);
    assert_eq!(lab.session("one")?, START);

    lab.commit("note.txt", "one\nthree\n")?;
    lab.stop("secrets", "runner-stopped", None)?;
    lab.stop("review", "quota", Some("claude"))?;
    let finding = json!([{
        "place": { "file": "note.txt", "line": 1 }, "kind": "must_fix",
        "claim": "It is wrong.", "trigger": "A start.", "remedy": "Turn it.",
    }]);
    assert_eq!(lab.answer(&finding)?.code, Some(1));
    let told = lab.blocked(&[])?;
    told.holds(
        1,
        &["blocked: secrets: its runner stopped\n", "waits: secrets\n"],
    );
    told.holds(1, &["can run now: switch-offs-added, review\n"]);
    told.lacks("quota");
    Ok(())
}

#[test]
fn a_damaged_file_is_named_with_its_repair_and_never_as_no_stop() -> Tested {
    let lab = Lab::new("blocked-damaged")?;
    lab.stop("review", "quota", Some("claude"))?;
    let file = lab.stored()?.ok_or("nothing is stored")?;
    let whole = fs::read_to_string(&file)?;
    let name = hard_eng::git::path_text(&file)?;
    for planted in [
        String::new(),
        whole.replace("quota", "silence"),
        whole.replace("work", "main"),
    ] {
        fs::write(&file, &planted)?;
        let told = lab.blocked(&[])?;
        told.refuses(&[name, "remove that file"]);
        told.lacks("no record of a stop");
        lab.stop("review", "quota", Some("claude"))?
            .refuses(&[name, "remove that file"]);
        assert_eq!(fs::read_to_string(&file)?, planted, "it is not replaced");
        let line = lab.session("next")?;
        assert!(
            line.contains(name) && line.contains("Next step: "),
            "{line}"
        );
    }
    let brief = lab.asks()?;
    assert_eq!(brief.code, Some(0), "{brief:?}");
    assert!(brief.out.starts_with("Review brief"), "{brief:?}");
    assert!(brief.err.contains(name), "{brief:?}");
    assert_eq!(lab.answer(&json!([]))?.code, Some(0), "the reply is kept");
    fs::write(&file, whole)?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    Ok(())
}

#[test]
fn a_review_that_was_asked_and_has_no_reply_is_told_as_no_answer_yet() -> Tested {
    let lab = Lab::new("blocked-asked")?;
    let brief = lab.asks()?;
    assert_eq!((brief.code, brief.err.as_str()), (Some(0), ""));
    let (head, base) = (lab.head()?, lab.base()?);
    let command = format!("`hard-eng review --base {base}");
    let told = lab.blocked(&[])?;
    told.holds(
        2,
        &[
            &format!("no answer yet: the review of {head} was asked at "),
            " UTC",
            &command,
        ],
    );
    told.lacks("blocked: ");
    assert_eq!(told, lab.blocked(&[])?, "equal input gives equal text");
    let line = lab.session("next")?;
    assert!(
        line.contains(&format!("The review of {head} was asked at ")),
        "{line}"
    );
    assert!(
        line.contains("has no answer yet") && line.contains(&command),
        "{line}"
    );
    assert_eq!(line, lab.session("next")?);

    lab.commit("more.txt", "more\n")?;
    lab.blocked(&[])?.holds(2, &[&head]);
    git(&lab.root, &["reset", "-q", "--hard", "HEAD~1"])?;
    git(&lab.root, &["commit", "-q", "--amend", "-m", "other"])?;
    lab.blocked(&[])?.holds(0, &[NONE]);
    assert_eq!(lab.session("amended")?, START);

    lab.asks()?;
    lab.blocked(&[])?.holds(2, &["no answer yet"]);
    assert_eq!(lab.answer(&json!([]))?.code, Some(0));
    lab.blocked(&[])?.holds(0, &[NONE]);
    assert_eq!(lab.session("answered")?, START);
    assert_eq!(lab.stored()?, None);
    Ok(())
}

#[test]
fn a_stop_of_the_asked_review_takes_the_place_of_no_answer_yet() -> Tested {
    let lab = Lab::new("blocked-asked-stop")?;
    let brief = lab.asks()?;
    let printed = brief.out.rsplit('`').nth(1).ok_or("no command")?;
    let printed = printed
        .replace("<cause>", "quota")
        .replace("<name>", "claude");
    let words: Vec<&str> = printed.split(' ').skip(1).collect();
    lab.start(&words)?.holds(0, &[NO_QUOTA]);
    let told = lab.blocked(&[])?;
    told.holds(1, &[NO_QUOTA]);
    told.lacks("no answer yet");
    Ok(())
}

#[test]
fn a_branch_and_a_project_folder_see_only_their_own_stop() -> Tested {
    let lab = Lab::new("blocked-own")?;
    assert_eq!(lab.session("before")?, START);
    lab.blocked(&[])?.holds(0, &[NONE]);
    lab.stop("review", "quota", Some("claude"))?;
    let below = lab.root.join("below");
    fs::create_dir_all(&below)?;
    let elsewhere = lab.start_in(&below, &["blocked"])?;
    elsewhere.refuses(&["another project folder", "hard-eng blocked --root "]);
    git(&lab.root, &["switch", "-q", "-c", "next"])?;
    let other = lab.blocked(&[])?;
    other.holds(0, &["no record of a stop on the branch `next`"]);
    assert_eq!(lab.session("other")?, START);
    let tree = lab.root.with_file_name("second");
    let name = hard_eng::git::path_text(&tree)?;
    git(&lab.root, &["worktree", "add", "-q", name, "work"])?;
    lab.start_in(&tree, &["blocked"])?.holds(1, &[NO_QUOTA]);
    let root = ["blocked", "--root", name];
    lab.start(&root)?.holds(1, &[NO_QUOTA]);
    Ok(())
}

#[test]
fn a_job_is_done_only_with_a_record_in_the_data_folder_that_passes() -> Tested {
    let lab = Lab::packages("blocked-records")?;
    assert_eq!(lab.repo.run("check")?.status.code(), Some(0));
    let elsewhere = lab.repo.records(&["js-format"])?;
    assert_eq!(elsewhere["js-format"].result, Outcome::Success);
    lab.stop("review", "quota", Some("claude"))?.lacks("done: ");
    lab.passes("check")?;
    lab.blocked(&[])?.holds(1, &["done: js-format, js-lint,"]);
    lab.repo.append(LIST, "\nexport const   dirty = 1;\n")?;
    let failed = lab.start(&["check", "--base", "main"])?;
    assert_eq!(failed.code, Some(1), "{failed:?}");
    let written = lab.stop("review", "quota", Some("claude"))?;
    written.holds(0, &["done: js-lint,", "can run now: js-format,"]);
    Ok(())
}

#[test]
fn an_analyzer_project_has_its_own_job_and_proof() -> Tested {
    let mut lab = Lab::new("blocked-dart")?;
    let home = lab.root.with_file_name("home");
    let sdk = home.join("flutter/bin/cache/dart-sdk");
    write(&sdk, "version", "3.14.2")?;
    let clean = r#"#!/bin/sh
case $2 in
    format) printf '%s\n' '{"path":"lib/main.dart","source":"int run() => 1;\n"}' ;;
    *) echo '{"version":1,"diagnostics":[]}' ;;
esac
"#;
    write(&sdk, "bin/dart", clean)?;
    fs::set_permissions(sdk.join("bin/dart"), fs::Permissions::from_mode(0o755))?;
    let list = json!({ "configVersion": 2, "packages": [
        { "name": "app", "rootUri": "../", "packageUri": "lib/" }
    ]});
    write(&lab.root, ".gitignore", ".dart_tool/\n")?;
    let config = ".dart_tool/package_config.json";
    write(&lab.root, config, &list.to_string())?;
    write(&lab.root, "lib/main.dart", "int run() => 1;\n")?;
    write(
        &lab.root,
        "analysis_options.yaml",
        include_str!("data/strict_dart.yaml"),
    )?;
    lab.commit("pubspec.yaml", "name: app\n")?;
    let bin = hard_eng::git::shown(&sdk.join("bin"));
    lab.env = vec![
        ("PATH", format!("{bin}:{}", std::env::var("PATH")?)),
        ("HOME", hard_eng::git::shown(&home)),
    ];
    lab.stop("review", "quota", Some("claude"))?.holds(
        0,
        &["secrets, dart-analyze, dart-format, ", "waits: review\n"],
    );
    lab.passes("check")?;
    lab.blocked(&[])?.holds(
        1,
        &["done: ", ", dart-analyze, dart-format, dart-dead-code\n"],
    );
    write(&lab.root, config, &list.to_string().replace("app", "other"))?;
    let told = lab.blocked(&[])?;
    let line = told
        .out
        .lines()
        .find(|line| line.starts_with("can run now: "));
    let line = line.unwrap_or_default();
    assert!(line.contains("dart-analyze"), "{told:?}");
    Ok(())
}

#[test]
fn two_stops_at_one_time_are_both_kept() -> Tested {
    let lab = Lab::new("blocked-both")?;
    std::thread::scope(|scope| {
        let runner = scope.spawn(|| {
            lab.stop("secrets", "runner-stopped", None)
                .map_err(|e| e.to_string())
        });
        let model = scope.spawn(|| {
            lab.stop("review", "quota", Some("claude"))
                .map_err(|e| e.to_string())
        });
        for said in [runner.join(), model.join()] {
            said.map_err(|_| "a stopped thread")??
                .holds(0, &["written"]);
        }
        Ok::<_, Box<dyn Error>>(())
    })?;
    lab.blocked(&[])?.holds(
        1,
        &["blocked: secrets: its runner stopped\nblocked: review: provider claude has no quota left\n"],
    );
    Ok(())
}
