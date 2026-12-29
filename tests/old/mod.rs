mod check;
mod first;
mod lint;
mod others;
mod types;

use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::faults;
use super::ws::{self, Repo, git, repo, text};

type Fine = Result<(), Box<dyn Error>>;

const FILE: &str = "hard-eng.old.json";
const WAITS: &str = "own-rules fixed-waits-tests";
const SHELL: &str = "missing test-not-run";
const NO_PRESENT: &str =
    "because no finished run of hard-eng whole is stored for the present files";
const README: &str = "missing starter-readme";

struct Said {
    code: Option<i32>,
    text: String,
}

impl Said {
    fn has(&self, line: &str) -> bool {
        self.text.lines().any(|said| said.trim_start() == line)
    }

    fn holds(&self, part: &str) -> bool {
        self.text.contains(part)
    }
}

/// A project with no package, so that a run starts only the tools of Python and the stand-in of the secret scanner.
fn plain(name: &str) -> Result<Repo, Box<dyn Error>> {
    let repo = repo(name, false)?;
    for entry in fs::read_dir(&repo.root)? {
        let path = entry?.path();
        if path.ends_with(".git") {
            continue;
        }
        if path.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    commit(&repo)?;
    Ok(repo)
}

fn put(repo: &Repo, file: &str, content: &str) -> Fine {
    let path = repo.root.join(file);
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    Ok(fs::write(path, content)?)
}

fn commit(repo: &Repo) -> Result<String, Box<dyn Error>> {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "--allow-empty", "-m", "all"])?;
    git(&repo.root, &["rev-parse", "HEAD"])
}

/// Each wait is one finding on a line of its own.
fn waits(numbers: impl IntoIterator<Item = usize>) -> String {
    let mut text = "page = __import__(\"playwright\")\n".to_owned();
    for number in numbers {
        let _ = writeln!(text, "page.wait_for_timeout({number})");
    }
    // A name that nothing uses is a finding of its own.
    if !text.contains("page.") {
        text.push_str("page.close()\n");
    }
    text
}

fn start(repo: &Repo, words: &[&str], env: &[(&str, &str)]) -> Result<Said, Box<dyn Error>> {
    let tools = repo.xdg.join("hard-eng/tools");
    if !tools.exists() {
        ws::command::link_tools(&tools)?;
    }
    let out = ws::program()?
        .args(words)
        .env("XDG_DATA_HOME", &repo.xdg)
        .envs(env.iter().copied())
        .current_dir(&repo.root)
        .output()?;
    Ok(Said {
        code: out.status.code(),
        text: text(&out.stdout) + &text(&out.stderr),
    })
}

fn whole_with(repo: &Repo, env: &[(&str, &str)]) -> Result<Said, Box<dyn Error>> {
    let records = hard_eng::git::path_text(&repo.records)?.to_owned();
    let said = start(repo, &["whole", "--records", &records], env)?;
    assert!(said.holds("hard-eng whole: "), "{}", said.text);
    Ok(said)
}

fn whole(repo: &Repo) -> Result<Said, Box<dyn Error>> {
    let said = whole_with(repo, &[])?;
    assert!(!said.holds("stopped: "), "{}", said.text);
    Ok(said)
}

fn old(repo: &Repo, words: &[&str]) -> Result<Said, Box<dyn Error>> {
    start(repo, &[&["old"], words].concat(), &[])
}

/// Runs, writes the first counts and commits them. Gives the commit.
fn started(repo: &Repo) -> Result<String, Box<dyn Error>> {
    whole(repo)?;
    let said = old(repo, &["start"])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    commit(repo)
}

fn row(rule: &str, [first, counted, now, allowed, must_go]: [u64; 5]) -> String {
    format!(
        "{rule}: first {first}, counted {counted}, now {now}, allowed {allowed}, must go {must_go}"
    )
}

fn entries(rows: &[(&str, u64, u64)]) -> String {
    let rows: Vec<String> = rows
        .iter()
        .map(|(rule, first, counted)| {
            format!("  {{\"rule\":\"{rule}\",\"first\":{first},\"counted\":{counted}}}")
        })
        .collect();
    format!("[\n{}\n]\n", rows.join(",\n"))
}

#[test]
fn a_moved_file_changes_no_finding_and_a_new_line_changes_one() -> Fine {
    let repo = plain("old-move")?;
    put(&repo, "tests/pages.py", &waits([10, 20, 20]))?;
    let base = started(&repo)?;
    fs::create_dir(repo.root.join("e2e"))?;
    git(&repo.root, &["mv", "tests/pages.py", "e2e/screens.py"])?;
    commit(&repo)?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(
        said.has("against the base: 0 findings gone, 0 new"),
        "{}",
        said.text
    );
    assert!(said.has(&row(WAITS, [3, 0, 3, 3, 0])), "{}", said.text);
    assert!(
        said.has(&format!("e2e/screens.py:2 {WAITS}")),
        "{}",
        said.text
    );
    assert_eq!(said.code, Some(0), "{}", said.text);

    let short = base.get(..12).ok_or("a short id")?;
    let line = format!("hard-eng old: the base commit {short} holds 3 findings");
    assert!(said.has(&line), "{}", said.text);

    put(&repo, "e2e/screens.py", &waits([10, 20, 30]))?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(
        said.has("against the base: 1 finding gone, 1 new"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn a_second_equal_line_is_a_second_finding_and_no_first_count_rises() -> Fine {
    let repo = plain("old-equal")?;
    put(&repo, "tests/pages.py", &waits([10, 20]))?;
    let base = started(&repo)?;
    let held = entries(&[(WAITS, 2, 0)]);
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
    put(&repo, "tests/pages.py", &waits([10, 20, 20]))?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(
        said.has("against the base: 0 findings gone, 1 new"),
        "{}",
        said.text
    );
    let above =
        format!("{WAITS}: now 3 is above the first count 2, so at least 1 finding is not old");
    assert!(said.has(&above), "{}", said.text);
    let again = old(&repo, &["start"])?;
    assert_eq!(again.code, Some(1), "{}", again.text);
    assert!(
        again.holds("hard-eng.old.json is there already"),
        "{}",
        again.text
    );
    fs::remove_file(repo.root.join(FILE))?;
    whole(&repo)?;
    let again = old(&repo, &["start"])?;
    assert_eq!(again.code, Some(1), "{}", again.text);
    assert!(
        again.holds("the last commit holds hard-eng.old.json"),
        "{}",
        again.text
    );
    assert!(!repo.root.join(FILE).exists());
    Ok(())
}

/// `dart format` of a stand-in that finds each file well formed.
const FORMATTED: &str = r#"[ "$2" != pub ] || exit 0
if [ "$2" = format ]; then
  for file in "$@"; do
    [ ! -f "$file" ] || printf '{"path":"%s","source":"%s"}\n' "$file" "$(awk '{ printf "%s\\n", $0 }' "$file")"
  done
  exit 0
fi
"#;

/// A Dart app whose analyzer is this script.
fn dart_app(name: &str, script: &str) -> Result<(Repo, String), Box<dyn Error>> {
    let repo = plain(name)?;
    put(&repo, "pubspec.yaml", "name: app\n")?;
    put(&repo, "lib/a.dart", "void main() {\n  call();\n}\n")?;
    let list = "{\"configVersion\":2,\"packages\":[{\"name\":\"app\",\"rootUri\":\"../\",\"packageUri\":\"lib/\",\"languageVersion\":\"3.0\"}]}";
    put(&repo, ".dart_tool/package_config.json", list)?;
    put(&repo, ".gitignore", ".dart_tool/\n")?;
    commit(&repo)?;
    let sdk = repo.root.with_file_name("sdk");
    fs::create_dir_all(sdk.join("bin"))?;
    fs::write(sdk.join("version"), "3.14.2")?;
    analyzer(&sdk, script)?;
    let path = format!(
        "{}:/usr/bin:/bin",
        hard_eng::git::path_text(&sdk.join("bin"))?
    );
    Ok((repo, path))
}

fn analyzer(sdk: &Path, script: &str) -> Fine {
    let dart = sdk.join("bin/dart");
    fs::write(&dart, format!("#!/bin/sh\n{FORMATTED}{script}"))?;
    Ok(fs::set_permissions(
        dart,
        fs::Permissions::from_mode(0o755),
    )?)
}

const FOUND: &str = "echo '{\"version\":1,\"diagnostics\":[{\"code\":\"undefined_function\",\"location\":{\"file\":\"lib/a.dart\",\"range\":{\"start\":{\"line\":2}}}}]}'\n";

#[test]
fn a_run_with_a_failing_tool_stores_nothing_and_names_the_job() -> Fine {
    let (repo, path) = dart_app(
        "old-failing",
        "echo 'Scanning 40 files'\necho 'timed out'\nexit 1\n",
    )?;
    let env = [("PATH", path.as_str())];
    let said = whole_with(&repo, &env)?;
    assert!(
        said.holds("stopped: dart-analyze: the result cannot be trusted: "),
        "{}",
        said.text
    );
    assert!(!said.holds("old findings"), "{}", said.text);
    let refused = start(&repo, &["old", "start"], &env)?;
    assert_eq!(refused.code, Some(1), "{}", refused.text);
    assert!(
        refused.holds("no finished run of hard-eng whole is stored for the present files"),
        "{}",
        refused.text
    );
    assert!(!repo.root.join(FILE).exists());

    analyzer(
        &repo.root.with_file_name("sdk"),
        &format!("{FOUND}exit 3\n"),
    )?;
    let said = whole_with(&repo, &env)?;
    assert!(!said.holds("stopped: "), "{}", said.text);
    let written = start(&repo, &["old", "start"], &env)?;
    assert_eq!(written.code, Some(0), "{}", written.text);
    let held = entries(&[("dart-analyze undefined_function", 1, 0)]);
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
    let store = repo.xdg.join("hard-eng/store");
    for entry in fs::read_dir(store)? {
        let report = fs::read_to_string(entry?.path().join("report"))?;
        assert!(!report.contains("Scanning"), "{report}");
    }
    commit(&repo)?;

    analyzer(&repo.root.with_file_name("sdk"), "exit 9\n")?;
    put(&repo, "lib/b.dart", "void other() {}\n")?;
    let said = whole_with(&repo, &env)?;
    let line = "old findings: what is owed is not known, because the run is not complete, and its findings are not stored";
    assert!(said.has(line), "{}", said.text);
    Ok(())
}

#[test]
fn a_run_that_an_input_changed_is_stopped_also_when_it_found_something() -> Fine {
    let script = format!("{FOUND}echo x >> \"$(dirname \"$0\")/../notes\"\nexit 3\n");
    let (repo, path) = dart_app("old-changed", &script)?;
    let said = whole_with(&repo, &[("PATH", &path)])?;
    assert!(
        said.has("stopped: dart-analyze: a file changed during the run, so no record was written"),
        "{}",
        said.text
    );
    let refused = old(&repo, &["start"])?;
    assert_eq!(refused.code, Some(1), "{}", refused.text);
    Ok(())
}

#[test]
fn a_run_of_the_same_files_replaces_the_stored_findings() -> Fine {
    let (repo, path) = dart_app("old-newest", &format!("{FOUND}exit 3\n"))?;
    let env = [("PATH", path.as_str())];
    whole_with(&repo, &env)?;
    analyzer(
        &repo.root.with_file_name("sdk"),
        "echo '{\"version\":1,\"diagnostics\":[]}'\n",
    )?;
    let said = whole_with(&repo, &env)?;
    assert!(said.holds("hard-eng whole: 0 findings"), "{}", said.text);
    let none = old(&repo, &["start"])?;
    assert_eq!(none.code, Some(0), "{}", none.text);
    assert!(none.holds("no finding is old"), "{}", none.text);
    assert!(!repo.root.join(FILE).exists());
    Ok(())
}

#[test]
fn a_secret_and_a_switch_off_are_never_old() -> Fine {
    let repo = plain("old-never")?;
    put(&repo, "tests/pages.py", &waits([10]))?;
    put(&repo, "notes.txt", "key = PLANTED-1\n")?;
    put(
        &repo,
        "a.js",
        "// prettier-ignore\nexport const size = 8;\n",
    )?;
    commit(&repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    whole(&repo)?;
    let said = old(&repo, &["start"])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let written = fs::read_to_string(repo.root.join(FILE))?;
    assert!(written.contains(WAITS), "{written}");
    assert!(!written.contains("secrets"), "{written}");
    assert!(!written.contains("switch-offs-added"), "{written}");
    assert!(
        said.has("notes.txt:1 secrets test.planted"),
        "{}",
        said.text
    );
    assert!(
        said.has("a.js:1 switch-offs-added switch-off"),
        "{}",
        said.text
    );
    let base = commit(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = "secrets test.planted: now 1, and a finding of the job secrets is never old, so all of them must go";
    assert!(said.has(line), "{}", said.text);
    Ok(())
}

#[test]
fn a_file_of_first_counts_that_is_not_understood_is_refused_by_name() -> Fine {
    let repo = plain("old-refused")?;
    let good = entries(&[(WAITS, 2, 1)]);
    for (content, why) in [
        (
            good.replace("\"counted\":1", "\"counted\":1,\"note\":\"x\""),
            "unknown field `note`",
        ),
        (
            entries(&[(WAITS, 2, 1), (WAITS, 2, 1)]),
            "two entries of the rule own-rules fixed-waits-tests",
        ),
        (entries(&[("", 2, 1)]), "an entry has no rule"),
        (
            entries(&[("secrets test.planted", 2, 1)]),
            "a finding of the job secrets is never old",
        ),
        (good.replace(":2", ":-2"), "invalid value"),
        ("{}\n".to_owned(), "expected a sequence"),
        (String::new(), "EOF"),
    ] {
        put(&repo, FILE, &content)?;
        let base = commit(&repo)?;
        let said = old(&repo, &["--base", &base])?;
        assert_eq!(said.code, Some(1), "{content}: {}", said.text);
        assert!(
            said.holds(&format!("{FILE} of the base commit cannot be read: ")),
            "{content}: {}",
            said.text
        );
        assert!(said.holds(why), "{content}: {}", said.text);
        assert!(!said.holds("must go"), "{content}: {}", said.text);
    }
    let said = whole(&repo)?;
    assert!(
        said.holds("old findings: hard-eng.old.json cannot be read: "),
        "{}",
        said.text
    );
    put(&repo, FILE, &good)?;
    let base = commit(&repo)?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has(&row(WAITS, [2, 1, 0, 2, 0])), "{}", said.text);
    assert_eq!(said.code, Some(0), "{}", said.text);
    Ok(())
}

/// The allowed count after each of the ten requests, worked out by hand.
const STEPS: [[u64; 3]; 10] = [
    [1, 9, 23],
    [1, 8, 20],
    [1, 7, 18],
    [1, 6, 15],
    [1, 5, 13],
    [1, 4, 10],
    [1, 3, 8],
    [1, 2, 5],
    [1, 1, 3],
    [0, 0, 0],
];

fn findings(repo: &Repo, [readme, shell, waited]: [u64; 3]) -> Fine {
    let start = if readme == 1 {
        "A new Flutter project.\n"
    } else {
        "Sells bread.\n"
    };
    put(repo, "README.md", &format!("# app\n\n{start}"))?;
    for number in 0..10 {
        let file = repo.root.join(format!("tests/test_{number}.sh"));
        if number < shell {
            put(
                repo,
                &format!("tests/test_{number}.sh"),
                "#!/bin/sh\nexit 0\n",
            )?;
        } else if file.exists() {
            fs::remove_file(file)?;
        }
    }
    put(
        repo,
        "tests/pages.py",
        &waits((0..usize::try_from(waited)?).map(|one| one + 1)),
    )
}

#[test]
fn one_ten_and_twenty_five_findings_are_gone_after_ten_requests() -> Fine {
    let repo = plain("old-steps")?;
    let firsts = [1, 10, 25];
    let rules = [README, SHELL, WAITS];
    let mut now = firsts;
    findings(&repo, now)?;
    let mut base = started(&repo)?;
    for (counted, allowed) in (0..).zip(STEPS) {
        let said = old(&repo, &["--base", &base])?;
        let must: [u64; 3] = std::array::from_fn(|at| now[at].saturating_sub(allowed[at]));
        for at in 0..3 {
            let line = row(
                rules[at],
                [firsts[at], counted, now[at], allowed[at], must[at]],
            );
            assert!(said.has(&line), "{line}: {}", said.text);
        }
        let sum: u64 = must.iter().sum();
        let word = if sum == 1 { "finding" } else { "findings" };
        assert!(
            said.has(&format!("This request must clear {sum} {word}")),
            "{}",
            said.text
        );
        let is_last = (0..3).any(|at| allowed[at] == 0 && must[at] > 0);
        let told = said.holds("A request that only clears its old findings can land first");
        assert_eq!(told, is_last, "{}", said.text);
        assert_eq!(said.code, Some(1), "{}", said.text);
        now = allowed;
        findings(&repo, now)?;
        whole(&repo)?;
        let said = old(&repo, &["count", "--base", &base])?;
        assert_eq!(said.code, Some(0), "{}", said.text);
        let said = old(&repo, &["--base", &base])?;
        assert_eq!(said.code, Some(0), "{}", said.text);
        assert!(said.has("Next step: none"), "{}", said.text);
        base = commit(&repo)?;
    }
    let held = entries(&[(README, 1, 10), (SHELL, 10, 10), (WAITS, 25, 10)]);
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has(&row(WAITS, [25, 10, 0, 0, 0])), "{}", said.text);
    Ok(())
}

#[test]
fn counting_a_request_twice_counts_it_once_and_keeps_the_stored_findings_true() -> Fine {
    let repo = plain("old-count")?;
    put(&repo, "tests/pages.py", &waits([10, 20]))?;
    let early = commit(&repo)?;
    let said = old(&repo, &["count", "--base", &early])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(
        said.holds("the base commit holds no hard-eng.old.json"),
        "{}",
        said.text
    );
    let base = started(&repo)?;
    let carried = old(&repo, &["--base", &base])?;
    whole(&repo)?;
    let judged = old(&repo, &["--base", &base])?;
    assert_eq!(carried.text, judged.text);
    for _ in 0..2 {
        let said = old(&repo, &["count", "--base", &base])?;
        assert_eq!(said.code, Some(0), "{}", said.text);
        let held = entries(&[(WAITS, 2, 1)]);
        assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
    }
    let said = old(&repo, &["--base", &base])?;
    assert!(
        said.has("now: counted in the present files"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn a_hotfix_owes_nothing_and_the_next_request_owes_the_same() -> Fine {
    let repo = plain("old-hotfix")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    for kind in ["hotfix", "small"] {
        let said = old(&repo, &["--base", &base, "--kind", kind])?;
        assert_eq!(said.code, Some(0), "{}", said.text);
        let line = format!(
            "A request of the kind {kind} owes nothing. The next request that owes must clear 2 findings"
        );
        assert!(said.has(&line), "{}", said.text);
    }
    let same = old(&repo, &["--base", &base])?;
    let named = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
    assert_eq!(same.code, Some(1), "{}", same.text);
    assert_eq!(same.text, named.text);
    assert!(
        same.has("This request must clear 2 findings"),
        "{}",
        same.text
    );
    assert_eq!(
        same.text
            .lines()
            .filter(|line| line.ends_with(WAITS))
            .count(),
        20
    );
    Ok(())
}

#[test]
fn a_base_with_no_stored_run_gets_no_number_and_a_command_that_makes_one() -> Fine {
    let repo = plain("old-unknown")?;
    let temp = repo.root.with_file_name("temp");
    fs::create_dir(&temp)?;
    let env = [("TMPDIR", hard_eng::git::path_text(&temp)?)];
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    put(&repo, FILE, &entries(&[(WAITS, 20, 0)]))?;
    let base = commit(&repo)?;
    put(&repo, "tests/more.py", "size = 1\n")?;
    let words = ["old", "--base", base.as_str()];
    let said = start(&repo, &words, &env)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let short = base.get(..12).ok_or("a short id")?;
    let line = format!(
        "hard-eng old: the findings of the base commit {short} are not known, because no finished run of hard-eng whole is stored for it"
    );
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("must go"), "{}", said.text);
    assert!(
        said.holds("It is not known what this request must clear"),
        "{}",
        said.text
    );

    let folder = temp.join(format!("hard-eng-{short}"));
    let shown = hard_eng::git::path_text(&folder)?;
    let make = format!("git worktree add --detach {shown} {short}");
    let judge = format!("hard-eng whole --root {shown}");
    for command in [&make, &judge] {
        assert!(said.has(command), "{command}: {}", said.text);
    }
    git(&repo.root, &make.split(' ').skip(1).collect::<Vec<_>>())?;
    let ran = start(&repo, &judge.split(' ').skip(1).collect::<Vec<_>>(), &env)?;
    assert!(ran.holds("20 findings"), "{}", ran.text);
    let said = start(&repo, &words, &env)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.has(&row(WAITS, [20, 0, 20, 18, 2])), "{}", said.text);
    let source = "now: counted in the base commit, because no finished run of hard-eng whole is stored for the present files";
    assert!(said.has(source), "{}", said.text);
    whole(&repo)?;
    let said = start(&repo, &words, &env)?;
    assert!(
        said.has("now: counted in the present files"),
        "{}",
        said.text
    );
    Ok(())
}

fn stored(repo: &Repo) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(repo.xdg.join("hard-eng/store"))? {
        let report = entry?.path().join("report");
        if report.is_file() && fs::read_to_string(&report)?.contains(WAITS) {
            found.push(report);
        }
    }
    Ok(found)
}

#[test]
fn a_damaged_stored_run_is_named_and_counts_as_none() -> Fine {
    let repo = plain("old-damaged")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    let reports = stored(&repo)?;
    assert_eq!(reports.len(), 2, "{reports:?}");
    for report in reports {
        fs::write(report, "{}")?;
    }
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(
        said.holds("the stored run is damaged (report does not match its digest)"),
        "{}",
        said.text
    );
    assert!(!said.holds("must go"), "{}", said.text);
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has(&row(WAITS, [20, 0, 20, 18, 2])), "{}", said.text);
    Ok(())
}

#[test]
fn a_branch_that_is_behind_is_compared_with_the_commit_it_started_from() -> Fine {
    let repo = plain("old-behind")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let from = started(&repo)?;
    git(&repo.root, &["branch", "work"])?;
    put(&repo, "notes.txt", "one\n")?;
    let tip = commit(&repo)?;
    let at = |id: &str| id.get(..12).map(str::to_owned).ok_or("a short id");
    let line = format!(
        "the branch started from {}, and {} is a later commit of the base. The numbers hold for the start. Bring the branch up to date to see those of the later commit",
        at(&from)?,
        at(&tip)?
    );
    let said = old(&repo, &["--base", &tip])?;
    assert!(!said.has(&line), "{}", said.text);
    git(&repo.root, &["checkout", "-q", "work"])?;
    let said = old(&repo, &["--base", &tip])?;
    assert!(said.has(&line), "{}", said.text);
    let first = format!(
        "hard-eng old: the base commit {} holds 20 findings",
        at(&from)?
    );
    assert!(said.has(&first), "{}", said.text);
    Ok(())
}

#[test]
fn a_whole_run_tells_what_the_next_request_owes_only_with_first_counts() -> Fine {
    let repo = plain("old-whole")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let said = whole(&repo)?;
    assert!(!said.holds("old findings"), "{}", said.text);
    started(&repo)?;
    let said = whole(&repo)?;
    let line = "old findings: the next request that owes must clear 2 of 20: 2 own-rules fixed-waits-tests";
    assert!(said.has(line), "{}", said.text);
    let last = said.text.lines().last().unwrap_or_default();
    assert!(last.starts_with("hard-eng whole: "), "{}", said.text);
    Ok(())
}

#[test]
fn a_request_that_brings_the_first_counts_owes_nothing() -> Fine {
    let repo = plain("old-first")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = commit(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("hard-eng old start"), "{}", said.text);
    started(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(
        said.holds("This request brings the first counts, so it owes nothing"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn a_request_cannot_make_its_own_new_findings_old() -> Fine {
    let repo = plain("old-own")?;
    put(&repo, "tests/pages.py", &waits(1..=10))?;
    let base = commit(&repo)?;
    put(&repo, "tests/pages.py", &waits(1..=40))?;
    commit(&repo)?;
    whole(&repo)?;
    assert_eq!(old(&repo, &["start"])?.code, Some(0));
    commit(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(
        said.holds("the findings of the base commit"),
        "{}",
        said.text
    );

    let with_file = git(&repo.root, &["rev-parse", "HEAD"])?;
    git(&repo.root, &["switch", "-q", "--detach", &base])?;
    whole(&repo)?;
    git(&repo.root, &["switch", "-q", "--detach", &with_file])?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = format!("{WAITS}: the first count is 40, and the base commit holds 10");
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("owes nothing"), "{}", said.text);

    let above =
        format!("{WAITS}: now 40 is above the first count 10, so at least 30 findings are not old");
    put(&repo, FILE, &entries(&[(WAITS, 10, 0)]))?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds(NO_PRESENT), "{}", said.text);
    assert!(said.has("Next step: hard-eng whole"), "{}", said.text);
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.has(&above), "{}", said.text);
    assert!(!said.holds("owes nothing"), "{}", said.text);

    for (now, first, counted, code) in [
        (10, 10, 0, 0),
        (8, 10, 0, 0),
        (9, 9, 0, 0),
        (10, 9, 0, 1),
        (10, 11, 0, 1),
        (10, 10, 1, 1),
    ] {
        put(&repo, "tests/pages.py", &waits(1..=now))?;
        put(&repo, FILE, &entries(&[(WAITS, first, counted)]))?;
        whole(&repo)?;
        let said = old(&repo, &["--base", &base])?;
        let case = format!("{now} {first} {counted}: {}", said.text);
        assert_eq!(said.code, Some(code), "{case}");
        assert_eq!(said.holds("owes nothing"), code == 0, "{case}");
    }
    Ok(())
}

#[test]
fn a_rule_with_no_first_count_stops_a_request_that_brings_the_file() -> Fine {
    let repo = plain("old-brought-rules")?;
    put(&repo, "tests/pages.py", &waits(1..=10))?;
    put(&repo, "README.md", "# app\n\nSells bread.\n")?;
    let base = commit(&repo)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    whole(&repo)?;
    put(&repo, FILE, &entries(&[(WAITS, 10, 0)]))?;
    for (file, content, line) in [
        (
            "notes.txt",
            "key = PLANTED-1\n",
            "secrets test.planted: now 1, and a finding of the job secrets is never old, so all of them must go".to_owned(),
        ),
        (
            "tests/test_one.sh",
            "exit 0\n",
            format!("{SHELL}: now 1, and it has no first count, so none of them is old"),
        ),
    ] {
        put(&repo, file, content)?;
        whole(&repo)?;
        let said = old(&repo, &["--base", &base])?;
        assert_eq!(said.code, Some(1), "{}", said.text);
        assert!(said.has(&line), "{line}: {}", said.text);
        fs::remove_file(repo.root.join(file))?;
    }
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    Ok(())
}

/// A project in a folder of the repository, with files that Git can follow and its first counts.
fn shop(top: &Repo, place: &str, count: usize) -> Fine {
    for part in ["cart", "shelf", "till"] {
        let text: String = (0..9)
            .map(|line| format!("print(\"{place} {part} {line}\")\n"))
            .collect();
        put(top, &format!("{place}/src/{part}.py"), &text)?;
    }
    put(top, &format!("{place}/tests/pages.py"), &waits(1..=count))
}

fn first_of(top: &Repo, place: &str, count: u64) -> Fine {
    put(
        top,
        &format!("{place}/{FILE}"),
        &entries(&[(WAITS, count, 0)]),
    )
}

/// The same repository, seen from the folder of one project.
fn inside(top: &Repo, place: &str) -> Repo {
    Repo {
        root: top.root.join(place),
        records: top.records.clone(),
        xdg: top.xdg.clone(),
        base: top.base.clone(),
    }
}

fn gone(top: &Repo, place: &str) -> Fine {
    Ok(fs::remove_dir_all(top.root.join(place))?)
}

#[test]
fn a_removed_project_gives_no_first_counts_to_one_that_moved_from_elsewhere() -> Fine {
    let top = plain("old-moved-two")?;
    shop(&top, "apps/shop", 10)?;
    first_of(&top, "apps/shop", 10)?;
    shop(&top, "apps/big", 50)?;
    first_of(&top, "apps/big", 50)?;
    let base = commit(&top)?;
    gone(&top, "apps/big")?;
    git(&top.root, &["mv", "apps/shop", "apps/store"])?;
    first_of(&top, "apps/store", 50)?;
    put(&top, "apps/store/tests/pages.py", &waits(1..=45))?;
    let store = inside(&top, "apps/store");
    whole(&store)?;
    let said = old(&store, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(!said.holds("apps/big"), "{}", said.text);
    let moved = "apps/shop/hard-eng.old.json moved here, so its first counts hold";
    assert!(said.has(moved), "{}", said.text);
    let above =
        format!("{WAITS}: now 45 is above the first count 10, so at least 35 findings are not old");
    assert!(said.has(&above), "{}", said.text);
    assert_eq!(old(&store, &["count", "--base", &base])?.code, Some(0));
    assert_eq!(
        fs::read_to_string(store.root.join(FILE))?,
        entries(&[(WAITS, 10, 1)])
    );
    Ok(())
}

#[test]
fn files_that_two_projects_share_do_not_choose_the_project_that_moved() -> Fine {
    let top = plain("old-moved-shared")?;
    for (place, count) in [("apps/shop", 10), ("apps/big", 50)] {
        shop(&top, place, count)?;
        first_of(&top, place, u64::try_from(count)?)?;
        for number in 0..12 {
            let text = format!("shared = {number}\n");
            put(&top, &format!("{place}/conf/{number}.toml"), &text)?;
        }
    }
    let base = commit(&top)?;
    let holds = |place: &str, from: &str, count: u64| -> Fine {
        let one = inside(&top, place);
        whole(&one)?;
        let said = old(&one, &["--base", &base, "--kind", "small"])?;
        let moved = format!("apps/{from}/hard-eng.old.json moved here, so its first counts hold");
        assert!(said.has(&moved), "{}", said.text);
        assert!(
            said.has(&row(
                WAITS,
                [count, 0, count, count - count / 10, count / 10]
            )),
            "{}",
            said.text
        );
        Ok(())
    };
    git(&top.root, &["mv", "apps/shop", "apps/a-store"])?;
    git(&top.root, &["mv", "apps/big", "apps/z-large"])?;
    holds("apps/a-store", "shop", 10)?;
    holds("apps/z-large", "big", 50)?;
    gone(&top, "apps/z-large")?;
    holds("apps/a-store", "shop", 10)?;

    // Only shared files are left, so nothing tells which project it was.
    for part in ["src", "tests", FILE] {
        let path = top.root.join("apps/a-store").join(part);
        if path.is_dir() {
            fs::remove_dir_all(path)?;
        } else {
            fs::remove_file(path)?;
        }
    }
    let one = inside(&top, "apps/a-store");
    let said = old(&one, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let why = "none gave more than half: apps/big/, apps/shop/. Next step: move each project folder in a request of its own";
    assert!(said.holds(why), "{}", said.text);
    Ok(())
}

#[test]
fn a_project_that_did_not_move_takes_no_first_counts_of_a_removed_one() -> Fine {
    let top = plain("old-not-moved")?;
    shop(&top, "apps/shop", 10)?;
    shop(&top, "apps/big", 50)?;
    first_of(&top, "apps/big", 50)?;
    let base = commit(&top)?;
    let shop = inside(&top, "apps/shop");
    whole(&shop)?;

    let honest = old(&shop, &["start"])?;
    assert_eq!(honest.code, Some(0), "{}", honest.text);
    gone(&top, "apps/big")?;
    whole(&shop)?;
    let said = old(&shop, &["--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(!said.holds("apps/big"), "{}", said.text);
    let said = old(&shop, &["count", "--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert_eq!(
        fs::read_to_string(shop.root.join(FILE))?,
        entries(&[(WAITS, 10, 0)])
    );

    first_of(&top, "apps/shop", 50)?;
    put(&shop, "tests/pages.py", &waits(1..=45))?;
    whole(&shop)?;
    let said = old(&shop, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = format!("{WAITS}: the first count is 50, and the base commit holds 10");
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("moved here"), "{}", said.text);
    Ok(())
}

#[test]
fn a_new_project_takes_no_first_counts_of_a_removed_or_a_copied_one() -> Fine {
    let top = plain("old-new-folder")?;
    shop(&top, "apps/big", 50)?;
    first_of(&top, "apps/big", 50)?;
    let base = commit(&top)?;

    shop(&top, "apps/copy", 50)?;
    for part in ["src/cart.py", "src/till.py", FILE] {
        fs::copy(
            top.root.join("apps/big").join(part),
            top.root.join("apps/copy").join(part),
        )?;
    }
    let copy = inside(&top, "apps/copy");
    whole(&copy)?;
    let line = format!("{WAITS}: the first count is 50, and the base commit holds 0");
    let said = old(&copy, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("moved here"), "{}", said.text);
    gone(&top, "apps/copy")?;

    gone(&top, "apps/big")?;
    put(&top, "apps/new/lib/start.py", "size = 1\n")?;
    put(&top, "apps/new/lib/end.py", "from os import path\n")?;
    let new = inside(&top, "apps/new");
    whole(&new)?;
    let said = old(&new, &["--base", &base])?;
    assert!(said.holds("There is no hard-eng.old.json"), "{}", said.text);
    assert!(!said.holds("apps/big"), "{}", said.text);
    put(&new, "tests/pages.py", &waits(101..=145))?;
    first_of(&top, "apps/new", 50)?;
    whole(&new)?;
    let said = old(&new, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("moved here"), "{}", said.text);
    Ok(())
}

#[test]
fn a_folder_that_the_base_has_did_not_move_also_when_most_files_came_from_another() -> Fine {
    let top = plain("old-filled")?;
    put(&top, "apps/shop/note.py", "size = 1\n")?;
    shop(&top, "apps/big", 50)?;
    first_of(&top, "apps/big", 50)?;
    let base = commit(&top)?;
    let filled = inside(&top, "apps/shop");
    whole(&filled)?;
    for part in ["src", "tests", FILE] {
        let from = format!("apps/big/{part}");
        git(&top.root, &["mv", &from, &format!("apps/shop/{part}")])?;
    }
    whole(&filled)?;
    let said = old(&filled, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = format!("{WAITS}: the first count is 50, and the base commit holds 0");
    assert!(said.has(&line), "{}", said.text);
    assert!(!said.holds("moved here"), "{}", said.text);
    Ok(())
}

#[test]
fn a_part_of_a_project_that_moves_out_takes_no_first_counts_along() -> Fine {
    let top = plain("old-split")?;
    shop(&top, "apps/shop", 10)?;
    first_of(&top, "apps/shop", 10)?;
    let base = commit(&top)?;
    fs::create_dir_all(top.root.join("apps/part"))?;
    for part in ["src", "tests"] {
        let from = format!("apps/shop/{part}");
        git(&top.root, &["mv", &from, &format!("apps/part/{part}")])?;
    }
    let part = inside(&top, "apps/part");
    let said = old(&part, &["count", "--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    first_of(&top, "apps/part", 10)?;
    whole(&part)?;
    let said = old(&part, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = format!("{WAITS}: the first count is 10, and the base commit holds 0");
    assert!(said.has(&line), "{}", said.text);
    Ok(())
}

#[test]
fn a_project_that_two_folders_gave_the_same_share_is_refused_with_their_names() -> Fine {
    let top = plain("old-two-places")?;
    for place in ["apps/one", "apps/two"] {
        shop(&top, place, 10)?;
        first_of(&top, place, 10)?;
    }
    let base = commit(&top)?;
    fs::create_dir_all(top.root.join("apps/both/src"))?;
    fs::create_dir_all(top.root.join("apps/both/tests"))?;
    for (from, file) in [("one", "src/cart.py"), ("two", "src/till.py")] {
        let from = format!("apps/{from}/{file}");
        git(&top.root, &["mv", &from, &format!("apps/both/{file}")])?;
    }
    gone(&top, "apps/one")?;
    gone(&top, "apps/two")?;
    let both = inside(&top, "apps/both");
    for words in [&["--base", &base][..], &["count", "--base", &base]] {
        let said = old(&both, words)?;
        assert_eq!(said.code, Some(1), "{}", said.text);
        for part in ["apps/one/", "apps/two/", "Next step: "] {
            assert!(said.holds(part), "{part}: {}", said.text);
        }
    }
    assert!(!both.root.join(FILE).exists());
    Ok(())
}

#[test]
fn a_damaged_file_of_another_removed_project_stops_nothing() -> Fine {
    let top = plain("old-damaged-other")?;
    shop(&top, "apps/shop", 10)?;
    first_of(&top, "apps/shop", 10)?;
    shop(&top, "apps/big", 50)?;
    put(&top, &format!("apps/big/{FILE}"), "damaged\n")?;
    let base = commit(&top)?;
    gone(&top, "apps/big")?;
    git(&top.root, &["mv", "apps/shop", "apps/store"])?;
    let store = inside(&top, "apps/store");
    whole(&store)?;
    let said = old(&store, &["--base", &base])?;
    assert!(said.has(&row(WAITS, [10, 0, 10, 9, 1])), "{}", said.text);
    assert!(!said.holds("cannot be read"), "{}", said.text);

    git(&top.root, &["reset", "-q", "--hard"])?;
    git(&top.root, &["mv", "apps/big", "apps/large"])?;
    let said = old(&inside(&top, "apps/large"), &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let why = "apps/big/hard-eng.old.json of the base commit cannot be read: ";
    assert!(said.holds(why), "{}", said.text);
    Ok(())
}

#[test]
fn a_project_that_leaves_the_top_folder_brings_no_first_counts() -> Fine {
    let top = plain("old-from-top")?;
    put(&top, "tests/pages.py", &waits(1..=10))?;
    let base = started(&top)?;
    fs::create_dir_all(top.root.join("apps/shop"))?;
    for part in ["tests", FILE] {
        git(&top.root, &["mv", part, &format!("apps/shop/{part}")])?;
    }
    let shop = inside(&top, "apps/shop");
    whole(&shop)?;
    let said = old(&shop, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = format!("{WAITS}: the first count is 10, and the base commit holds 0");
    assert!(said.has(&line), "{}", said.text);

    let top = plain("old-to-top")?;
    put(&top, "apps/shop/tests/pages.py", &waits(1..=10))?;
    first_of(&top, "apps/shop", 10)?;
    let base = commit(&top)?;
    whole(&top)?;
    for part in ["tests", FILE] {
        git(&top.root, &["mv", &format!("apps/shop/{part}"), part])?;
    }
    whole(&top)?;
    let said = old(&top, &["--base", &base])?;
    assert!(!said.holds("moved here"), "{}", said.text);
    assert!(
        said.holds("This request brings the first counts, so it owes nothing"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn two_projects_of_one_repository_never_share_a_stored_run() -> Fine {
    let mut repo = plain("old-two-projects")?;
    let top = repo.root.clone();
    put(&repo, "one/tests/pages.py", &waits(1..=2))?;
    put(&repo, "two/tests/pages.py", &waits(1..=5))?;
    commit(&repo)?;
    repo.root = top.join("one");
    whole(&repo)?;
    repo.root = top.join("two");
    let said = old(&repo, &["start"])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("no finished run"), "{}", said.text);
    Ok(())
}

#[test]
fn a_moved_project_folder_keeps_its_first_counts() -> Fine {
    let mut repo = plain("old-folder-move")?;
    let top = repo.root.clone();
    put(&repo, "apps/shop/tests/pages.py", &waits(1..=10))?;
    commit(&repo)?;
    repo.root = top.join("apps/shop");
    let base = started(&repo)?;
    repo.root = top.clone();
    git(&repo.root, &["mv", "apps/shop", "apps/store"])?;
    repo.root = top.join("apps/store");
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(
        said.holds("apps/shop/hard-eng.old.json moved here"),
        "{}",
        said.text
    );
    assert!(said.has(&row(WAITS, [10, 0, 10, 9, 1])), "{}", said.text);
    assert_eq!(old(&repo, &["count", "--base", &base])?.code, Some(0));
    assert_eq!(
        fs::read_to_string(repo.root.join(FILE))?,
        entries(&[(WAITS, 10, 1)])
    );
    put(&repo, FILE, &entries(&[(WAITS, 30, 0)]))?;
    put(&repo, "tests/pages.py", &waits(1..=30))?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base, "--kind", "hotfix"])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    Ok(())
}

#[test]
fn first_counts_that_the_base_got_later_are_not_brought_by_the_branch() -> Fine {
    let repo = plain("old-later")?;
    put(&repo, "tests/pages.py", &waits(1..=10))?;
    commit(&repo)?;
    git(&repo.root, &["branch", "behind"])?;
    let tip = started(&repo)?;
    git(&repo.root, &["switch", "-q", "behind"])?;
    git(&repo.root, &["checkout", "-q", &tip, "--", FILE])?;
    put(&repo, "note.txt", "one\n")?;
    commit(&repo)?;
    let said = old(&repo, &["--base", &tip])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("bring the branch up to date"), "{}", said.text);
    Ok(())
}

#[test]
fn present_files_with_no_stored_run_are_not_known_also_when_the_base_owes_nothing() -> Fine {
    let repo = plain("old-unknown")?;
    put(&repo, "tests/pages.py", &waits(1..=5))?;
    let base = started(&repo)?;
    put(&repo, "tests/pages.py", &waits(1..=50))?;
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(
        said.holds("It is not known what this request must clear"),
        "{}",
        said.text
    );
    assert!(!said.holds("must clear 0"), "{}", said.text);
    Ok(())
}

#[test]
fn a_file_name_cannot_send_a_control_character() -> Fine {
    let repo = plain("old-names")?;
    put(&repo, "tests/test_a\u{1b}[31m.sh", "#!/bin/sh\nexit 0\n")?;
    let base = started(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(
        said.has(&format!("tests/test_a [31m.sh {SHELL}")),
        "{:?}",
        said.text
    );
    assert!(!said.text.contains('\u{1b}'), "{:?}", said.text);
    Ok(())
}

#[test]
fn a_file_that_git_ignores_is_not_written() -> Fine {
    let repo = plain("old-ignored")?;
    put(&repo, ".gitignore", "hard-eng.old.json\n")?;
    put(&repo, "tests/pages.py", &waits([1, 2]))?;
    whole(&repo)?;
    let said = old(&repo, &["start"])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("Git ignores"), "{}", said.text);
    assert!(!repo.root.join(FILE).exists());
    Ok(())
}

#[test]
fn the_space_around_a_line_is_no_part_of_a_finding() -> Fine {
    let repo = plain("old-space")?;
    put(&repo, "tests/pages.py", &waits([1, 2]))?;
    let base = started(&repo)?;
    let inside = "page = __import__(\"playwright\")\nif page:\n    page.wait_for_timeout(1)\n    page.wait_for_timeout(2)\n";
    put(&repo, "tests/pages.py", inside)?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base])?;
    assert!(
        said.has("against the base: 0 findings gone, 0 new"),
        "{}",
        said.text
    );
    Ok(())
}

#[test]
fn a_move_of_versions_owes_nothing_and_no_word_makes_another_change_one() -> Fine {
    let repo = plain("old-versions")?;
    let manifest = "tools/other/package.json";
    put(
        &repo,
        manifest,
        r#"{ "dependencies": { "alpha": "1.9.0" } }"#,
    )?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    let typed = ["--base", base.as_str(), "--kind", "version-only"];
    let refused =
        |why: &str| format!("hard-eng: this change is not of the kind version-only: {why}\n");
    let said = old(&repo, &typed)?;
    assert_eq!(said.code, Some(2), "{}", said.text);
    assert_eq!(said.text, refused(". no file changes"));

    put(
        &repo,
        manifest,
        r#"{ "dependencies": { "alpha": "1.10.0" } }"#,
    )?;
    let line = "A request of the kind version-only owes nothing. The next request that owes must clear 2 findings";
    let named = old(&repo, &typed)?;
    let found = old(&repo, &["--base", &base])?;
    for said in [&named, &found] {
        assert_eq!(said.code, Some(0), "{}", said.text);
        assert!(said.has(line), "{}", said.text);
    }
    let why = "the kind is version-only, because this change only moves versions (1 move)";
    assert!(found.has(why), "{}", found.text);
    let ordinary = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
    assert_eq!(ordinary.code, Some(1), "{}", ordinary.text);

    put(
        &repo,
        manifest,
        r#"{ "dependencies": { "alpha": "1.10.0", "beta": "1.0.0" } }"#,
    )?;
    let said = old(&repo, &typed)?;
    assert_eq!(said.code, Some(2), "{}", said.text);
    let why = format!("{manifest} beta is added to dependencies");
    assert_eq!(said.text, refused(&why));
    let said = old(&repo, &["--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let line = "It is not known what this request must clear. For the findings of the base commit it is 2 findings";
    assert!(said.has(line), "{}", said.text);
    Ok(())
}

#[test]
fn wrong_words_give_the_form_and_the_code_two() -> Fine {
    let repo = plain("old-words")?;
    for words in [
        &[][..],
        &["--base"],
        &["--root", "."],
        &["--base", "HEAD", "--base", "HEAD"],
        &["--base", "HEAD", "--kind", "class-a"],
        &["start", "--base", "HEAD"],
        &["count"],
        &["count", "--base", "HEAD", "--kind", "hotfix"],
        &["stop"],
    ] {
        let said = old(&repo, words)?;
        assert_eq!(said.code, Some(2), "{words:?}: {}", said.text);
        assert!(
            said.text
                .starts_with("usage: hard-eng old --base <commit> [--root <dir>] [--kind "),
            "{words:?}: {}",
            said.text
        );
    }
    Ok(())
}

#[test]
fn five_thousand_findings_are_counted_and_twenty_are_told() -> Fine {
    let repo = plain("old-many")?;
    put(&repo, "tests/pages.py", &waits(1..=5000))?;
    let base = started(&repo)?;
    let began = std::time::Instant::now();
    let said = old(&repo, &["--base", &base])?;
    println!("old with 5000 findings: {:?}", began.elapsed());
    assert!(
        said.has(&row(WAITS, [5000, 0, 5000, 4500, 500])),
        "{}",
        said.text
    );
    assert!(said.has("and 4981 more"), "{}", said.text);
    let told = said.text.lines().filter(|line| line.ends_with(WAITS));
    assert_eq!(told.count(), 20, "{}", said.text);
    let again = old(&repo, &["--base", &base])?;
    assert_eq!(said.text, again.text);
    Ok(())
}

#[test]
fn a_changed_file_of_first_counts_is_named_and_written_again_from_the_base() -> Fine {
    let repo = plain("old-tampered")?;
    put(&repo, "tests/pages.py", &waits([10, 20]))?;
    let base = started(&repo)?;
    let line = format!(
        "{FILE} is not that of the base commit, and it does not count one request more. This command writes it from the base commit: hard-eng old count --base {base}"
    );
    for content in [entries(&[(WAITS, 9, 0)]), entries(&[(WAITS, 3, 1)])] {
        put(&repo, FILE, &content)?;
        whole(&repo)?;
        for kind in ["ordinary", "hotfix"] {
            let said = old(&repo, &["--base", &base, "--kind", kind])?;
            assert_eq!(said.code, Some(1), "{}", said.text);
            assert!(said.has(&line), "{}", said.text);
        }
        old(&repo, &["count", "--base", &base])?;
        let held = entries(&[(WAITS, 2, 1)]);
        assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
        let said = old(&repo, &["--base", &base])?;
        assert_eq!(said.code, Some(0), "{}", said.text);
    }
    fs::remove_file(repo.root.join(FILE))?;
    let said = old(&repo, &["--base", &base])?;
    assert!(said.has(&line), "{}", said.text);
    let outside = repo.root.with_file_name("outside.json");
    fs::write(&outside, "kept")?;
    std::os::unix::fs::symlink(&outside, repo.root.join(FILE))?;
    let said = old(&repo, &["count", "--base", &base])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    assert!(said.holds("it is not a regular file"), "{}", said.text);
    assert_eq!(fs::read_to_string(outside)?, "kept");
    Ok(())
}

/// The branch that a release goes into held fewer findings than the branch that got the file first.
#[test]
fn a_first_count_can_be_lowered_down_to_zero_and_its_entry_stays() -> Fine {
    const OTHER: &str = "a rule";
    let repo = plain("old-lowered")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    started(&repo)?;
    put(&repo, FILE, &entries(&[(OTHER, 25, 1), (WAITS, 20, 1)]))?;
    put(&repo, "tests/pages.py", &waits(1..=9))?;
    let base = commit(&repo)?;
    whole(&repo)?;
    let named = "is not that of the base commit, and it does not count one request more";
    for (rows, is_named, code) in [
        (vec![(OTHER, 12, 2), (WAITS, 12, 2)], false, 0),
        (vec![(OTHER, 0, 2), (WAITS, 12, 2)], false, 0),
        (vec![(OTHER, 0, 2), (WAITS, 20, 2)], false, 0),
        // A lower count allows less at once.
        (vec![(OTHER, 25, 2), (WAITS, 10, 2)], false, 1),
        (vec![(OTHER, 25, 2), (WAITS, 0, 2)], false, 1),
        // Nothing rises, no request is taken back, and an entry stays.
        (vec![(OTHER, 26, 2), (WAITS, 20, 2)], true, 1),
        (vec![(OTHER, 12, 0), (WAITS, 12, 2)], true, 1),
        (vec![(WAITS, 20, 2)], true, 1),
    ] {
        put(&repo, FILE, &entries(&rows))?;
        whole(&repo)?;
        let said = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
        assert_eq!(said.code, Some(code), "{rows:?}: {}", said.text);
        assert_eq!(said.holds(named), is_named, "{rows:?}: {}", said.text);
    }
    // The command that counts leaves the lower file as it is.
    put(&repo, FILE, &entries(&[(OTHER, 0, 1), (WAITS, 12, 1)]))?;
    old(&repo, &["count", "--base", &base])?;
    let held = fs::read_to_string(repo.root.join(FILE))?;
    assert_eq!(held, entries(&[(OTHER, 0, 2), (WAITS, 12, 2)]));

    // A finding that comes back after its count went down to 0 is not old.
    put(&repo, FILE, &entries(&[(OTHER, 9, 1), (WAITS, 0, 1)]))?;
    put(&repo, "tests/pages.py", "")?;
    let base = commit(&repo)?;
    put(&repo, FILE, &entries(&[(OTHER, 9, 2), (WAITS, 0, 2)]))?;
    put(&repo, "tests/pages.py", &waits(1..=2))?;
    whole(&repo)?;
    let said = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let above = format!("{WAITS}: now 2 is above the first count 0");
    assert!(said.holds(&above), "{}", said.text);
    Ok(())
}

/// A release goes into a branch whose file has no entry for a rule that was cleared and brought down to 0.
#[test]
fn an_entry_at_zero_of_a_rule_that_the_base_file_lacks_lets_a_release_pass() -> Fine {
    const OTHER: &str = "a rule";
    let repo = plain("old-aside")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    put(&repo, "tests/pages.py", &waits(3..=20))?;
    for (first, code) in [(0, 0), (1, 1)] {
        put(&repo, FILE, &entries(&[(OTHER, first, 1), (WAITS, 20, 1)]))?;
        whole(&repo)?;
        let said = old(&repo, &["--base", &base, "--kind", "ordinary"])?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
    }
    Ok(())
}

#[test]
fn a_finding_of_a_rule_that_the_base_file_lacks_is_new_at_a_first_count_of_zero() -> Fine {
    let repo = plain("old-aside-new")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    put(&repo, "tests/pages.py", &waits(3..=20))?;
    put(&repo, FILE, &entries(&[(SHELL, 0, 1), (WAITS, 20, 1)]))?;
    let above = format!("{SHELL}: now 1 is above the first count 0");
    for (is_found, kind, code) in [
        (false, "ordinary", 0),
        (true, "ordinary", 1),
        (true, "small", 1),
        (true, "hotfix", 1),
    ] {
        if is_found {
            put(&repo, "tests/test_1.sh", "#!/bin/sh\nexit 0\n")?;
        }
        whole(&repo)?;
        let said = old(&repo, &["--base", &base, "--kind", kind])?;
        assert_eq!(said.code, Some(code), "{is_found} {kind}: {}", said.text);
        assert_eq!(said.holds(&above), is_found, "{kind}: {}", said.text);
    }
    Ok(())
}

#[test]
fn counting_a_request_keeps_an_entry_at_zero_that_the_base_file_lacks() -> Fine {
    const OTHER: &str = "a rule";
    let repo = plain("old-aside-count")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    // A small request counts nothing, and a wrong file is written again from the base commit.
    put(&repo, FILE, &entries(&[(OTHER, 0, 0), (WAITS, 25, 0)]))?;
    put(&repo, "notes.md", "# Notes\n\nOne line.\n")?;
    let said = old(&repo, &["count", "--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let held = entries(&[(OTHER, 0, 0), (WAITS, 20, 0)]);
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);

    let work: String = (0..30).map(|step| format!("print({step})\n")).collect();
    put(&repo, "src/steps.py", &work)?;
    whole(&repo)?;
    let said = old(&repo, &["count", "--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let held = entries(&[(OTHER, 0, 0), (WAITS, 20, 1)]);
    assert_eq!(fs::read_to_string(repo.root.join(FILE))?, held);
    Ok(())
}

/// A new version starts a rule again whose findings are above what the file allows, and that took counted requests back.
#[test]
fn a_lower_first_count_allows_what_is_there_after_the_counted_requests_too() -> Fine {
    let repo = plain("old-lower-counted")?;
    put(&repo, "tests/pages.py", &waits(1..=10))?;
    started(&repo)?;
    put(&repo, FILE, &entries(&[(WAITS, 20, 5)]))?;
    let base = commit(&repo)?;
    for (first, code) in [(20, 0), (19, 0), (18, 1), (11, 1), (10, 1)] {
        put(&repo, FILE, &entries(&[(WAITS, first, 5)]))?;
        whole(&repo)?;
        let said = old(&repo, &["--base", &base, "--kind", "small"])?;
        assert_eq!(said.code, Some(code), "{first}: {}", said.text);
    }
    // With one count more the merged file allows one step less, and the next request would have to pay for it.
    for (first, counted, code) in [(20, 6, 0), (19, 6, 1)] {
        put(&repo, FILE, &entries(&[(WAITS, first, counted)]))?;
        whole(&repo)?;
        let said = old(&repo, &["--base", &base, "--kind", "small"])?;
        assert_eq!(said.code, Some(code), "{first} {counted}: {}", said.text);
    }
    Ok(())
}

/// The command that writes the file from the base commit cannot help a release: the branch asks for its own file again.
#[test]
fn a_refused_release_names_the_counts_that_its_branch_must_lower_first() -> Fine {
    const OTHER: &str = "a rule";
    let repo = plain("old-release-step")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    let base = started(&repo)?;
    put(&repo, "tests/pages.py", &waits(1..=7))?;
    put(&repo, FILE, &entries(&[(OTHER, 1, 1), (WAITS, 25, 1)]))?;
    whole(&repo)?;
    let ask = ["--base", base.as_str(), "--kind", "ordinary"];
    let said = old(&repo, &ask)?;
    assert_eq!(said.code, Some(1), "{}", said.text);
    let step = format!(
        "in a request of its own. It clears what is above them. An ordinary request clears its own share too and is counted with hard-eng old count:\n{OTHER}: first 0\n{WAITS}: first 20\n"
    );
    assert!(said.holds(&step), "{}", said.text);

    put(&repo, FILE, &entries(&[(OTHER, 0, 1), (WAITS, 20, 1)]))?;
    whole(&repo)?;
    let said = old(&repo, &ask)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(!said.holds("releases a branch"), "{}", said.text);

    // The request into the branch that does what the step says.
    let branch = plain("old-release-branch")?;
    put(&branch, "tests/pages.py", &waits(1..=25))?;
    let base = started(&branch)?;
    put(&branch, "tests/pages.py", &waits(1..=18))?;
    whole(&branch)?;
    assert_eq!(old(&branch, &["count", "--base", &base])?.code, Some(0));
    let base = commit(&branch)?;
    put(&branch, FILE, &entries(&[(WAITS, 20, 1)]))?;
    let ask = ["--base", base.as_str()];
    let said = old(&branch, &ask)?;
    assert_eq!(said.code, Some(1), "nothing cleared: {}", said.text);
    put(&branch, "tests/pages.py", &waits(1..=16))?;
    whole(&branch)?;
    let said = old(&branch, &["count", "--base", &base])?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let said = old(&branch, &ask)?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    assert!(fs::read_to_string(branch.root.join(FILE))?.contains("\"first\":20"));
    Ok(())
}

/// With a first count below what is there, each later request would be stopped, and no request can raise it.
#[test]
fn a_request_that_owes_nothing_brings_no_first_count_below_its_findings() -> Fine {
    const OTHER: &str = "a rule";
    let repo = plain("old-too-low")?;
    put(&repo, "tests/pages.py", &waits(1..=20))?;
    started(&repo)?;
    put(&repo, FILE, &entries(&[(OTHER, 5, 0), (WAITS, 25, 0)]))?;
    let base = commit(&repo)?;
    for kind in ["small", "hotfix"] {
        let ask = ["--base", base.as_str(), "--kind", kind];
        for (rows, code) in [
            (vec![(OTHER, 5, 0), (WAITS, 25, 0)], 0),
            (vec![(OTHER, 0, 0), (WAITS, 20, 0)], 0),
            (vec![(OTHER, 5, 0), (WAITS, 19, 0)], 1),
            (vec![(OTHER, 5, 0), (WAITS, 0, 0)], 1),
        ] {
            put(&repo, FILE, &entries(&rows))?;
            whole(&repo)?;
            let said = old(&repo, &ask)?;
            assert_eq!(said.code, Some(code), "{kind} {rows:?}: {}", said.text);
            let next = "Next step: write no first count into hard-eng.old.json that allows less";
            assert_eq!(
                said.holds(next),
                code == 1,
                "{kind} {rows:?}: {}",
                said.text
            );
        }
        // With no run over these files nobody knows if the lower count holds.
        put(&repo, FILE, &entries(&[(OTHER, 4, 0), (WAITS, 24, 0)]))?;
        put(&repo, "tests/more.py", kind)?;
        let said = old(&repo, &ask)?;
        assert_eq!(said.code, Some(1), "{kind}: {}", said.text);
        assert!(said.holds("Next step: hard-eng whole"), "{}", said.text);
    }
    Ok(())
}

#[test]
fn a_project_in_a_folder_of_the_repository_has_its_own_first_counts() -> Fine {
    let repo = plain("old-folder")?;
    put(&repo, "tests/pages.py", &waits([10]))?;
    put(&repo, "apps/shop/tests/pages.py", &waits(1..=20))?;
    commit(&repo)?;
    let records = hard_eng::git::path_text(&repo.records)?.to_owned();
    let root = ["--root", "apps/shop"];
    let judge = [&["whole", "--records", &records][..], &root].concat();
    start(&repo, &judge, &[])?;
    let said = old(&repo, &[&["start"][..], &root].concat())?;
    assert_eq!(said.code, Some(0), "{}", said.text);
    let held = entries(&[(WAITS, 20, 0)]);
    let written = repo.root.join("apps/shop").join(FILE);
    assert_eq!(fs::read_to_string(written)?, held);
    let base = commit(&repo)?;
    let said = old(&repo, &[&["--base", &base][..], &root].concat())?;
    assert!(said.has(&row(WAITS, [20, 0, 20, 18, 2])), "{}", said.text);
    assert!(
        said.has("Next step: clear 2 findings, then hard-eng whole --root apps/shop"),
        "{}",
        said.text
    );
    let said = old(&repo, &["--base", &base])?;
    assert!(said.holds("There is no hard-eng.old.json"), "{}", said.text);
    Ok(())
}

#[test]
fn a_package_that_the_types_job_refuses_leaves_nothing_stored() -> Fine {
    let repo = ws::ready("old-refused-types")?;
    let settings = repo.root.join("packages/app-one/tsconfig.json");
    let good = fs::read_to_string(&settings)?;
    let bad = good.replacen('{', "{\n  \"compilerOptions\": { \"checkJs\": false },", 1);
    fs::write(&settings, bad)?;
    put(
        &repo,
        "packages/shared/src/bad.ts",
        "export const one: string = 8;\n",
    )?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let said = whole_with(&repo, &[])?;
    let line = "stopped: js-types: a part of the project is not judged, the first is packages/app-one/tsconfig.json: checkJs is not on";
    assert!(said.has(line), "{}", said.text);
    let refused = old(&repo, &["start"])?;
    assert_eq!(refused.code, Some(1), "{}", refused.text);
    assert!(
        refused.holds("Next step: hard-eng whole, and repair each line that starts with stopped"),
        "{}",
        refused.text
    );
    fs::write(&settings, good)?;
    whole(&repo)?;
    let written = old(&repo, &["start"])?;
    assert_eq!(written.code, Some(0), "{}", written.text);
    let held = fs::read_to_string(repo.root.join(FILE))?;
    assert!(
        held.contains("{\"rule\":\"js-types TS2322\",\"first\":1,\"counted\":0}"),
        "{held}"
    );
    Ok(())
}

#[test]
fn a_project_with_no_installed_package_leaves_nothing_stored() -> Fine {
    let repo = repo("old-no-install", false)?;
    faults::store_list(&repo.xdg, faults::NONE_KNOWN, 0)?;
    let said = whole_with(&repo, &[])?;
    let line = "stopped: Digest refused (nothing is installed). Install the project packages.";
    assert!(said.has(line), "{}", said.text);
    let refused = old(&repo, &["start"])?;
    assert_eq!(refused.code, Some(1), "{}", refused.text);
    assert!(!repo.root.join(FILE).exists());
    Ok(())
}
