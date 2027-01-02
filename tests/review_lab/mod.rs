//! The lab of the review tests: a project with a branch, and the starts of the program in it.

use super::command;
use super::scratch::scratch;
use super::sealed::own_git;
use super::support::write;
use hard_eng::tools::sha256_hex;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

type Tested = Result<(), Box<dyn Error>>;

pub(crate) const NONE: &str = r#"{"findings":[]}"#;

pub(crate) struct Lab {
    pub(crate) root: PathBuf,
    pub(crate) data: PathBuf,
    pub(crate) replies: PathBuf,
    /// The settings file of the person who starts the program.
    pub(crate) person: PathBuf,
    /// The PATH that the program is started with, where a test puts its own tools first.
    pub(crate) path: Option<String>,
}

/// The code, the output and the error text of one start.
#[derive(Debug)]
pub(crate) struct Said {
    pub(crate) code: Option<i32>,
    pub(crate) out: String,
    pub(crate) err: String,
}

impl Said {
    pub(crate) fn first(&self) -> &str {
        self.out.lines().next().unwrap_or_default()
    }

    #[track_caller]
    pub(crate) fn is(&self, code: i32, word: &str) {
        assert_eq!(self.code, Some(code), "{self:?}");
        assert_eq!(self.first(), format!("hard-eng review: {word}"), "{self:?}");
        assert_eq!(self.err, "");
        // Nothing is left to do after a clean review, and each other answer says what is.
        let last = self.out.lines().next_back().unwrap_or_default();
        assert_eq!(last.starts_with("Next step: "), word != "clean", "{self:?}");
    }

    #[track_caller]
    pub(crate) fn is_brief(&self, round: u32) {
        assert_eq!(self.code, Some(0), "{self:?}");
        let start = format!("Review brief: round {round} of ");
        assert!(self.first().starts_with(&start), "{self:?}");
    }

    #[track_caller]
    pub(crate) fn refuses(&self, part: &str) {
        assert_eq!(self.code, Some(1), "{self:?}");
        assert_eq!(self.out, "", "{self:?}");
        assert!(self.err.contains(part), "{part:?} is not in {self:?}");
        assert!(self.err.contains("Next step: "), "{self:?}");
    }
}

impl Lab {
    /// `main` with one commit, and the branch `work` with one more commit that adds `a.txt`.
    pub(crate) fn new(name: &str) -> Result<Lab, Box<dyn Error>> {
        let top = scratch(name)?;
        let lab = Lab {
            root: top.join("project"),
            data: top.join("data"),
            replies: top.join("replies"),
            person: top.join("person"),
            path: None,
        };
        fs::create_dir_all(&top)?;
        fs::write(&lab.person, "")?;
        fs::create_dir_all(&lab.root)?;
        fs::create_dir_all(&lab.replies)?;
        lab.git(&["init", "-q", "-b", "main"])?;
        lab.commit("base.txt", "one\ntwo\n")?;
        lab.git(&["switch", "-q", "-c", "work"])?;
        lab.commit("a.txt", "first\n")?;
        Ok(lab)
    }

    pub(crate) fn git(&self, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let out = own_git(&self.root)
            .args(["-c", "user.name=f", "-c", "user.email=f@example.invalid"])
            .args(args)
            .output()?;
        assert!(out.status.success(), "{args:?} {out:?}");
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    pub(crate) fn commit(&self, file: &str, text: &str) -> Tested {
        write(&self.root, file, text)?;
        self.git(&["add", "-A"])?;
        self.git(&["commit", "-q", "-m", file])?;
        Ok(())
    }

    /// A remote has the present commit, so its checks were judged before the push.
    pub(crate) fn pushed(&self) -> Tested {
        self.git(&["update-ref", "refs/remotes/origin/work", "HEAD"])?;
        Ok(())
    }

    pub(crate) fn head(&self) -> Result<String, Box<dyn Error>> {
        self.git(&["rev-parse", "HEAD"])
    }

    pub(crate) fn review(&self, more: &[&str]) -> Result<Said, Box<dyn Error>> {
        self.review_on("main", more)
    }

    pub(crate) fn review_on(&self, base: &str, more: &[&str]) -> Result<Said, Box<dyn Error>> {
        self.start(&[&["review", "--base", base], more].concat())
    }

    /// Where the program asks for the case of a point, the answer is that no test shows it.
    pub(crate) fn start(&self, args: &[&str]) -> Result<Said, Box<dyn Error>> {
        const ANSWER: &str =
            "  no test: It is a text. (Judge whether a test could show this fault)\n";
        loop {
            let mut said = self.start_once(args)?;
            said.out = said.out.replace(ANSWER, "");
            let mut printed = said.err.split('`').skip(1).step_by(2);
            let asked = printed.find_map(|part| {
                part.strip_prefix("hard-eng ")?
                    .strip_suffix(" --reason <text>")
            });
            let Some(asked) = asked.filter(|asked| asked.contains(" --case ")) else {
                return Ok(said);
            };
            let words = asked.split(' ').map(|word| word.trim_matches('\''));
            let words: Vec<&str> = words.chain(["--reason", "It is a text."]).collect();
            let kept = self.start_once(&words)?;
            assert_eq!(kept.code, Some(0), "{kept:?}");
        }
    }

    pub(crate) fn start_once(&self, args: &[&str]) -> Result<Said, Box<dyn Error>> {
        let mut program = command::program()?;
        if let Some(path) = &self.path {
            program.env("PATH", path);
        }
        let out: Output = program
            .args(args)
            .env("XDG_DATA_HOME", &self.data)
            .env_remove("XDG_CONFIG_HOME")
            .env("HOME", "/absent/home")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", &self.person)
            .current_dir(&self.root)
            .output()?;
        Ok(Said {
            code: out.status.code(),
            out: String::from_utf8(out.stdout)?,
            err: String::from_utf8(out.stderr)?,
        })
    }

    pub(crate) fn reply(&self, json: &str) -> Result<Said, Box<dyn Error>> {
        self.reply_on("main", json)
    }

    pub(crate) fn reply_on(&self, base: &str, json: &str) -> Result<Said, Box<dyn Error>> {
        self.hand_in(base, &self.keyed(base, json)?)
    }

    /// The reply with the key that the brief for this base gives now, or that a brief of the whole diff has.
    pub(crate) fn keyed(&self, base: &str, json: &str) -> Result<String, Box<dyn Error>> {
        let brief = self.review_on(base, &[])?.out;
        let given = brief
            .split_once("in this form:\n{\"diff\":\"")
            .and_then(|(_, rest)| Some(rest.split_once('"')?.0.to_owned()));
        let key = match given {
            Some(key) => key,
            None => self.whole_key(base)?,
        };
        Ok(with_key(&key, &walked(&brief, json)))
    }

    pub(crate) fn whole_key(&self, base: &str) -> Result<String, Box<dyn Error>> {
        let start = self.git(&["merge-base", base, "HEAD"])?;
        Ok(format!("{start}..{}", self.head()?))
    }

    /// Moves `main` by one commit, and the branch `work` onto it.
    pub(crate) fn rebase_on(&self, file: &str, text: &str) -> Tested {
        self.git(&["switch", "-q", "main"])?;
        self.commit(file, text)?;
        self.git(&["switch", "-q", "work"])?;
        self.git(&["rebase", "-q", "-X", "theirs", "main"])?;
        Ok(())
    }

    pub(crate) fn hand_in(&self, base: &str, text: &str) -> Result<Said, Box<dyn Error>> {
        write(&self.replies, "reply.json", text)?;
        let file = self.replies.join("reply.json");
        let file = hard_eng::git::path_text(&file)?;
        self.review_on(base, &["--reply", file])
    }

    /// Starts the first review command that an output prints, as a person would.
    pub(crate) fn follow(&self, said: &Said) -> Result<Said, Box<dyn Error>> {
        let text = format!("{}{}", said.out, said.err);
        let printed = text
            .split('`')
            .skip(1)
            .step_by(2)
            .find_map(|part| part.strip_prefix("hard-eng "))
            .ok_or_else(|| format!("no command in {said:?}"))?;
        let words = printed.split(' ').map(|word| word.trim_matches('\''));
        self.start(&words.collect::<Vec<_>>())
    }

    /// Hands a reply in with the command that a brief prints.
    pub(crate) fn follow_with(&self, brief: &Said, json: &str) -> Result<Said, Box<dyn Error>> {
        write(&self.replies, "reply.json", &self.keyed("main", json)?)?;
        let file = self.replies.join("reply.json");
        let file = hard_eng::git::path_text(&file)?;
        self.follow(&Said {
            code: brief.code,
            out: brief.out.replace("<file>", file),
            err: String::new(),
        })
    }

    /// Runs the first Git step of a refusal in a shell, from the folder above the project.
    pub(crate) fn run_step_from_above(&self, said: &Said) -> Tested {
        let (_, step) = said.err.split_once("Next step: ").ok_or("no step")?;
        let (step, _) = step.split_once(", then").ok_or("no end of the step")?;
        let step = step.split(" (and").next().unwrap_or_default();
        let ran = std::process::Command::new("bash")
            .args(["-c", step])
            .current_dir(self.root.parent().ok_or("no folder above")?)
            .status()?;
        assert!(ran.success(), "{step}");
        Ok(())
    }

    pub(crate) fn top(&self) -> &Path {
        self.root.parent().unwrap_or(&self.root)
    }

    pub(crate) fn stored(&self) -> Result<Vec<PathBuf>, Box<dyn Error>> {
        let mut found = vec![];
        for folder in fs::read_dir(self.data.join("hard-eng/reviews"))? {
            for file in fs::read_dir(folder?.path())? {
                let path = file?.path();
                if path.extension().is_some_and(|end| end == "json") {
                    found.push(path);
                }
            }
        }
        found.sort();
        Ok(found)
    }
}

pub(crate) fn with_key(key: &str, json: &str) -> String {
    let end = end_mark(key);
    json.replace(
        "{\"findings\"",
        &format!("{{\"diff\":\"{key}\",\"end\":\"{end}\",\"findings\""),
    )
}

/// A clean reply names the first changed file of a first brief as the line it walked.
pub(crate) fn walked(brief: &str, json: &str) -> String {
    let first = brief
        .split_once("\nChanged files:\n  ")
        .and_then(|(_, rest)| rest.lines().next())
        .map(|file| file.split(" (").next().unwrap_or(file));
    match first {
        Some(file) if brief.starts_with("Review brief: round 1 ") => json.replace(
            "\"findings\":[]}",
            &format!("\"findings\":[],\"checked\":[\"{file}:1\"]}}"),
        ),
        _ => json.to_owned(),
    }
}

pub(crate) fn end_mark(key: &str) -> String {
    let mark = sha256_hex(format!("end of {key}").as_bytes());
    mark.chars().take(12).collect()
}
