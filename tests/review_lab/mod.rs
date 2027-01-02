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

/// The stored text with one part changed and a true digest for it.
pub(crate) fn sealed_again(whole: &str, from: &str, to: &str) -> Result<String, Box<dyn Error>> {
    let changed = whole.replace(from, to);
    let (_, record) = changed.split_once(",\"record\":").ok_or("no record")?;
    let record = record.strip_suffix('}').ok_or("no end")?;
    let digest = sha256_hex(record.as_bytes());
    Ok(format!("{{\"digest\":\"{digest}\",\"record\":{record}}}"))
}

pub(crate) fn finding(file: &str, kind: &str, line: Option<u32>) -> String {
    let line = line.map_or_else(String::new, |line| format!(",\"line\":{line}"));
    format!(
        "{{\"findings\":[{{\"place\":{{\"file\":\"{file}\"{line}}},\"kind\":\"{kind}\",\"claim\":\"It is wrong.\",\"trigger\":\"A start.\",\"remedy\":\"Turn it.\"}}]}}"
    )
}

pub(crate) fn must_fix(file: &str) -> String {
    finding(file, "must_fix", Some(1))
}

/// A branch with a long file that round 1 read, and one open point in `file`.
#[track_caller]
pub(crate) fn read_once(name: &str, file: &str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::new(name)?;
    lab.commit("long.txt", &"a long line of the first round\n".repeat(40))?;
    lab.commit(file, "wrong\n")?;
    lab.reply(&must_fix(file))?.is(1, "repair");
    Ok(lab)
}

#[track_caller]
pub(crate) fn is_whole(brief: &Said) {
    assert!(brief.out.contains("\nThe whole diff, "), "{brief:?}");
    assert!(brief.out.contains("\n+a long line"), "{brief:?}");
}

/// Round 1 reads a branch that renames `base.txt`; then `main` adds a line to the old name.
#[track_caller]
pub(crate) fn renamed(name: &str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::new(name)?;
    lab.git(&["switch", "-q", "main"])?;
    lab.commit("base.txt", &"a line of the base\n".repeat(30))?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["rebase", "-q", "main"])?;
    lab.git(&["mv", "base.txt", "moved.txt"])?;
    lab.git(&["commit", "-q", "-m", "moved"])?;
    lab.reply(NONE)?.is(0, "clean");
    let more = format!("{}carried\n", "a line of the base\n".repeat(30));
    lab.rebase_on("base.txt", &more)?;
    assert!(lab.git(&["show", "HEAD:moved.txt"])?.ends_with("carried"));
    Ok(lab)
}

/// Runs each Git command of a brief, from a folder of the project.
#[track_caller]
pub(crate) fn read_by_commands(
    lab: &Lab,
    brief: &Said,
    folder: &str,
) -> Result<String, Box<dyn Error>> {
    let steps = brief.out.lines().filter_map(|line| {
        let step = line.trim().strip_prefix('`')?.strip_suffix('`')?;
        step.starts_with("git diff ").then(|| step.to_owned())
    });
    let mut read = String::new();
    for step in steps {
        let ran = std::process::Command::new("bash")
            .args(["-c", &step])
            .current_dir(lab.root.join(folder))
            .output()?;
        assert!(ran.status.success(), "{step}");
        read.push_str(&String::from_utf8(ran.stdout)?);
    }
    Ok(read)
}

pub(crate) const GONE: &str = "  note: its file is no longer in the change: report it again only when the fault now stands in another file\n";

/// Point `number` as a brief lists it, up to the line of its remedy.
pub(crate) fn listed(number: u32, place: &str) -> String {
    format!(
        "\nPoint {number} (must fix) {place}\n  claim: It is wrong.\n  trigger: A start.\n  remedy: Turn it.\n"
    )
}

/// As many lines of code, each with a word of its own.
pub(crate) fn code(name: &str, count: u32) -> String {
    (0..count)
        .map(|line| format!("export const {name}{line} = {line};\n"))
        .collect()
}

/// The commands that a refusal prints for one part.
pub(crate) struct Printed {
    pub(crate) told: String,
    pub(crate) folder: PathBuf,
    pub(crate) base: String,
}

/// Makes the folder of each part with the printed command.
#[track_caller]
pub(crate) fn parts(said: &Said) -> Result<Vec<Printed>, Box<dyn Error>> {
    let mut found = Vec::new();
    let (_, steps) = said.err.split_once("Next step: ").ok_or("no step")?;
    for part in steps.split("\nPart ").skip(1) {
        let mut commands = part.split('`').skip(1).step_by(2);
        let mut command = commands.next().ok_or("no command")?;
        if command.starts_with("git ") {
            let ran = std::process::Command::new("bash")
                .args(["-c", command])
                .status()?;
            assert!(ran.success(), "{command}");
            command = commands.next().ok_or("no review command")?;
        }
        let words: Vec<&str> = command.split(' ').collect();
        let after = |flag: &str| {
            let at = words.iter().position(|word| *word == flag)?;
            words.get(at + 1).map(|word| (*word).to_owned())
        };
        found.push(Printed {
            told: part.lines().next().unwrap_or_default().to_owned(),
            base: after("--base").ok_or("no base")?,
            folder: after("--root").ok_or("no folder")?.into(),
        });
    }
    Ok(found)
}

impl Lab {
    pub(crate) fn on_part(&self, part: &Printed, more: &[&str]) -> Result<Said, Box<dyn Error>> {
        let folder = hard_eng::git::path_text(&part.folder)?;
        let args = ["review", "--base", &part.base, "--root", folder];
        self.start(&[&args[..], more].concat())
    }

    #[track_caller]
    pub(crate) fn reply_on_part(&self, part: &Printed, json: &str) -> Result<Said, Box<dyn Error>> {
        let brief = self.on_part(part, &[])?;
        assert_eq!(brief.code, Some(0), "{brief:?}");
        let (_, rest) = brief
            .out
            .split_once("in this form:\n{\"diff\":\"")
            .ok_or("no form")?;
        let key = rest.split('"').next().unwrap_or_default();
        write(
            &self.replies,
            "part.json",
            &with_key(key, &walked(&brief.out, json)),
        )?;
        let file = self.replies.join("part.json");
        self.on_part(part, &["--reply", hard_eng::git::path_text(&file)?])
    }
}

/// A branch with four commits of 150 new lines, and a test beside the first one.
pub(crate) fn large(name: &str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::new(name)?;
    for file in ["one", "two", "three", "four"] {
        write(&lab.root, &format!("src/{file}/a.ts"), &code(file, 150))?;
        if file == "one" {
            write(&lab.root, "src/one/a.test.ts", &code("tested", 900))?;
        }
        lab.git(&["add", "-A"])?;
        lab.git(&["commit", "-q", "-m", file])?;
    }
    Ok(lab)
}

/// A branch with one part for each file of 300 new lines, where only the first one is not read.
#[track_caller]
pub(crate) fn three_parts(name: &str) -> Result<(Lab, Printed), Box<dyn Error>> {
    let lab = Lab::new(name)?;
    lab.git(&["switch", "-q", "-C", "work", "main"])?;
    for (file, row) in [("src/a.ts", "first"), ("b.ts", "second"), ("c.ts", "third")] {
        lab.commit(file, &code(row, 300))?;
    }
    let found = parts(&lab.review(&[])?)?;
    assert_eq!(found.len(), 3, "{name}");
    for part in found.iter().skip(1) {
        lab.reply_on_part(part, NONE)?.is(0, "clean");
    }
    let first = found.into_iter().next().ok_or("no part")?;
    Ok((lab, first))
}

/// Five files of one commit, so that each open round beside them asks five joins of Git.
pub(crate) const FIVE: [&str; 5] = [
    "src/a/one.ts",
    "src/a/two.ts",
    "src/a/three.ts",
    "src/a/four.ts",
    "src/a/five.ts",
];

pub(crate) fn commit_five(lab: &Lab) -> Tested {
    for file in FIVE {
        let name = file.replace(['/', '.'], "_");
        write(
            &lab.root,
            file,
            &format!("{}{}", code("base", 80), code(&name, 60)),
        )?;
    }
    lab.git(&["add", "-A"])?;
    lab.git(&["commit", "-q", "-m", "five"])?;
    Ok(())
}

/// Open rounds of another branch that change the same files in as many ways, as a project with a long history has.
#[track_caller]
pub(crate) fn open_rounds_beside(lab: &Lab, files: &[&str], count: usize) -> Tested {
    let base = code("base", 80);
    lab.git(&["switch", "-q", "main"])?;
    for file in files {
        write(&lab.root, file, &base)?;
    }
    lab.git(&["add", "-A"])?;
    lab.git(&["commit", "-q", "-m", "base"])?;
    lab.git(&["switch", "-q", "work"])?;
    lab.git(&["rebase", "-q", "main"])?;
    lab.git(&["switch", "-q", "-c", "others", "main"])?;
    let theirs = |round: &str| {
        base.replacen(
            "export const base0 = 0;",
            &format!("export const theirs{round} = 0;"),
            1,
        )
    };
    for file in files {
        write(&lab.root, file, &theirs(""))?;
    }
    lab.git(&["add", "-A"])?;
    lab.git(&["commit", "-q", "-m", "others"])?;
    lab.reply(&must_fix(files.first().ok_or("no file")?))?
        .is(1, "repair");
    let head = lab.head()?;
    let main = lab.git(&["rev-parse", "main"])?;
    let mut stream = String::new();
    for round in 0..count {
        stream.push_str(
            "commit refs/heads/others-many\ncommitter f <f@example.invalid> 0 +0000\ndata 0\n",
        );
        if round == 0 {
            stream.push_str(&format!("from {main}\n"));
        }
        for file in files {
            let text = theirs(&round.to_string());
            stream.push_str(&format!(
                "M 100644 inline {file}\ndata {}\n{text}\n",
                text.len()
            ));
        }
    }
    let mut import = own_git(&lab.root)
        .args(["fast-import", "--quiet"])
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    std::io::Write::write_all(
        &mut import.stdin.take().ok_or("no input")?,
        stream.as_bytes(),
    )?;
    assert!(import.wait()?.success());
    let heads = lab.git(&["rev-list", "others-many"])?;
    lab.git(&["switch", "-q", "work"])?;
    for file in lab.stored()? {
        let whole = fs::read_to_string(&file)?;
        let Some((_, record)) = whole.trim_end().split_once(",\"record\":") else {
            continue;
        };
        let record = record.strip_suffix('}').ok_or("no end")?;
        let (start, life) = record.split_once("\"lives\":[").ok_or("no lives")?;
        if !start.contains("\"branch\":\"others\"") {
            continue;
        }
        let life = life.strip_suffix("]}").ok_or("no end of the lives")?;
        let lives: Vec<String> = heads.lines().map(|one| life.replace(&head, one)).collect();
        let record = format!("{start}\"lives\":[{}]}}", lives.join(","));
        let digest = sha256_hex(record.as_bytes());
        fs::write(
            &file,
            format!("{{\"digest\":\"{digest}\",\"record\":{record}}}"),
        )?;
        return Ok(());
    }
    Err("no record of the other branch".into())
}

pub(crate) const SUM: &str = "packages/sum/sum.ts";

pub(crate) const SUM_TEST: &str = "packages/sum/sum.test.ts";

pub(crate) const TITLE: &str = "adds two numbers";

pub(crate) fn sum(sign: &str) -> String {
    format!("export const sum = (a: number, b: number): number => a {sign} b;\n")
}

pub(crate) fn sum_test(title: &str, wanted: u32) -> String {
    format!(
        "import {{ expect, test }} from \"bun:test\";\nimport {{ sum }} from \"./sum\";\n\ntest(\"{title}\", () => {{\n  expect(sum(2, 3)).toBe({wanted});\n}});\n"
    )
}

/// A project with one package, whose change has a must-fix point.
#[track_caller]
pub(crate) fn project_with_point(name: &str) -> Result<Lab, Box<dyn Error>> {
    let lab = Lab::new(name)?;
    lab.git(&["switch", "-q", "main"])?;
    write(&lab.root, ".gitignore", "node_modules\n")?;
    write(
        &lab.root,
        "bun.lock",
        r#"{"lockfileVersion": 2, "configVersion": 1, "workspaces": {"": {"name": "t"}, "packages/sum": {"name": "@t/sum", "version": "1.0.0"}}, "packages": {"@t/sum": ["@t/sum@workspace:packages/sum"]}}"#,
    )?;
    write(
        &lab.root,
        "packages/sum/package.json",
        r#"{"name":"@t/sum","version":"1.0.0"}"#,
    )?;
    lab.commit(
        "package.json",
        r#"{"name":"t","private":true,"workspaces":["packages/*"]}"#,
    )?;
    lab.git(&["switch", "-q", "-C", "work", "main"])?;
    lab.commit(SUM, &sum("-"))?;
    command::link_tools(&lab.data.join("hard-eng/tools"))?;
    lab.reply(&must_fix(SUM))?.is(1, "repair");
    Ok(lab)
}

impl Lab {
    pub(crate) fn show(&self) -> Result<Said, Box<dyn Error>> {
        self.start_once(&["review", "--base", "main"])
    }

    pub(crate) fn case(&self, point: &str, title: &str) -> Result<Said, Box<dyn Error>> {
        self.start_once(&[
            "review", "--base", "main", "--case", point, "--test", SUM_TEST, "--title", title,
        ])
    }
}

pub(crate) const TOTAL: &str = "functions/total.ts";

pub(crate) const TOTAL_TEST: &str = "functions/total.test.ts";

pub(crate) fn total(sign: &str) -> String {
    format!("export const total = (a: number, b: number): number => a {sign} b;\n")
}

/// A test of Deno that throws `fault` when the sum is wrong.
pub(crate) fn total_test(fault: &str) -> String {
    format!(
        "import {{ total }} from \"./total.ts\";\n\nclass AssertionError extends Error {{\n  constructor(message: string) {{\n    super(message);\n    this.name = \"AssertionError\";\n  }}\n}}\n\nDeno.test(\"adds\", () => {{\n  if (total(2, 3) !== 5) {{\n    throw new {fault}(\"expected 5\");\n  }}\n}});\n"
    )
}
