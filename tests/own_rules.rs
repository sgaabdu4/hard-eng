mod scratch;
mod ws;

use hard_eng::record::Outcome;
use serde_json::Value;
use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

struct Ran {
    passed: bool,
    said: String,
    result: Option<Outcome>,
}

impl Ran {
    fn own(&self) -> Vec<&str> {
        self.said
            .lines()
            .filter(|line| line.ends_with(" (own-rules)") || line.starts_with("own-rules: "))
            .collect()
    }
}

fn put(repo: &Repo, path: &str, body: impl AsRef<[u8]>) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn commit(repo: &mut Repo) -> Fine {
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    Ok(())
}

fn old_line(count: usize) -> String {
    let findings = if count == 1 { "finding" } else { "findings" };
    format!("own-rules: {count} old {findings} on lines that this change does not touch")
}

fn check(repo: &Repo) -> Result<Ran, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    Ok(Ran {
        passed: out.status.success(),
        said: text(&out.stdout) + &text(&out.stderr),
        result: repo
            .records(&["own-rules"])?
            .remove("own-rules")
            .map(|record| record.result),
    })
}

struct Planted {
    path: &'static str,
    bad: &'static str,
    good: &'static str,
    finding: &'static str,
}

const PLANTED: [Planted; 5] = [
    Planted {
        path: "packages/shared/src/flags.ts",
        bad: "export const size = 8;\nexport const seen = new Array(size).fill(false);\n",
        good: "export const size = 8;\nexport const seen = new Uint8Array(size);\n",
        finding: "packages/shared/src/flags.ts:2 hot-path-bool-array (own-rules)",
    },
    Planted {
        path: "tools/match.py",
        bad: "import re\n\ndef valid(text):\n    return re.match(\"a+\", text)\n",
        good: "import re\n\nWORD = re.compile(\"a+\")\n\ndef valid(text):\n    return WORD.match(text)\n",
        finding: "tools/match.py:4 hot-path-regex-in-function (own-rules)",
    },
    Planted {
        path: "app/lib/match.dart",
        bad: "bool valid(String text) {\n  return RegExp('a+').hasMatch(text);\n}\n",
        good: "final word = RegExp('a+');\nbool valid(String text) {\n  return word.hasMatch(text);\n}\n",
        finding: "app/lib/match.dart:2 hot-path-regex-in-function (own-rules)",
    },
    Planted {
        path: "web/card.css",
        bad: ".card {\n  transition: all 1s;\n}\n",
        good: ".card {\n  transition: height 1s;\n}\n",
        finding: "web/card.css:2 ui-transition-all (own-rules)",
    },
    Planted {
        path: ".github/workflows/cache.yml",
        bad: "jobs:\n  suite:\n    runs-on: self-hosted\n    steps:\n      - uses: actions/cache@v4\n        with:\n          path: ~/.cache/ms-playwright\n",
        good: "jobs:\n  suite:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/cache@v4\n        with:\n          path: ~/.cache/ms-playwright\n",
        finding: ".github/workflows/cache.yml:2 workflow-cache-warnings (own-rules)",
    },
];

#[test]
fn a_bad_added_line_of_each_language_fails_with_its_rule_and_line_and_the_good_form_passes() -> Fine
{
    let repo = ready("own-planted")?;
    for case in &PLANTED {
        put(&repo, case.path, case.bad)?;
    }
    let installed = "tools/node_modules/match.py";
    put(&repo, installed, PLANTED[1].bad)?;
    git(&repo.root, &["add", "-f", installed])?;
    let listed = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    assert!(
        text(&listed.stdout).contains("\"job\":\"own-rules\""),
        "{listed:?}"
    );
    let ran = check(&repo)?;
    let mut wanted: Vec<&str> = PLANTED.iter().map(|case| case.finding).collect();
    wanted.sort_unstable();
    let mut found = ran.own();
    found.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    assert!(!ran.passed);
    assert_eq!(ran.result, Some(Outcome::Failure));

    for case in &PLANTED {
        repo.edit(case.path, |_| case.good.to_owned())?;
    }
    let ran = check(&repo)?;
    assert_eq!(ran.own(), Vec::<&str>::new(), "{}", ran.said);
    assert_eq!(ran.result, Some(Outcome::Success));
    Ok(())
}

#[test]
fn the_evidence_is_read_back_and_the_owner_of_keys_gives_the_key_of_the_record() -> Fine {
    let repo = ready("own-evidence")?;
    put(&repo, PLANTED[1].path, "")?;
    repo.append(PLANTED[1].path, PLANTED[1].bad)?;
    let ran = check(&repo)?;
    let record = repo
        .records(&["own-rules"])?
        .remove("own-rules")
        .ok_or(ran.said.clone())?;
    let hard_eng::record::Evidence::ToolReport { path } = &record.evidence else {
        return Err("the evidence is not a report".into());
    };
    let evidence: Value = serde_json::from_slice(&fs::read(path)?)?;
    assert_eq!(evidence["scanned"], 1);
    assert_eq!(evidence["old"], 0);
    assert_eq!(evidence["findings"][0]["file"], "tools/match.py");
    assert_eq!(evidence["findings"][0]["line"], 4);
    assert_eq!(
        evidence["findings"][0]["rule"],
        "hot-path-regex-in-function"
    );
    let absent = std::path::PathBuf::from("/absent/bun").into();
    let keys = hard_eng::check::keys(&repo.root, &repo.base, &absent)?;
    assert_eq!(keys.jobs.get("own-rules"), Some(&Ok(record.inputs)));
    Ok(())
}

const VALID: &str = "import re\n\ndef valid(text):\n    return re.match(\"a+\", text)\n";

fn at(path: &str, line: usize, rule: &str) -> String {
    format!("{path}:{line} {rule} (own-rules)")
}

fn regex_at(path: &str, line: usize) -> String {
    at(path, line, "hot-path-regex-in-function")
}

fn assert_own(repo: &Repo, wanted: &[String], passed: bool) -> Fine {
    let ran = check(repo)?;
    let mut found = ran.own();
    found.sort_unstable();
    let mut wanted: Vec<&str> = wanted.iter().map(String::as_str).collect();
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{}", ran.said);
    let result = if passed {
        Outcome::Success
    } else {
        Outcome::Failure
    };
    assert_eq!(ran.result, Some(result), "{}", ran.said);
    Ok(())
}

#[test]
fn an_old_finding_stays_old_after_edits_around_it_and_a_second_copy_blocks() -> Fine {
    let mut repo = ready("own-old")?;
    put(&repo, "tools/match.py", VALID)?;
    commit(&mut repo)?;

    repo.append(
        "tools/match.py",
        "\ndef size(text):\n    return len(text)\n",
    )?;
    assert_own(&repo, &[old_line(1)], true)?;

    repo.edit("tools/match.py", |body| {
        body.replace("import re\n", "import re\n\nLIMIT = 8\nSTEP = 2\n")
    })?;
    assert_own(&repo, &[old_line(1)], true)?;

    repo.append(
        "tools/match.py",
        "\ndef again(text):\n    return re.match(\"a+\", text)\n",
    )?;
    assert_own(&repo, &[old_line(1), regex_at("tools/match.py", 13)], false)
}

#[test]
fn an_edit_inside_a_finding_keeps_it_old_and_an_edit_that_makes_one_blocks() -> Fine {
    let mut repo = ready("own-inside")?;
    let split = |pattern: &str, subject: &str| {
        format!(
            "import re\n\ndef valid(pattern, text):\n    return re.match(\n        {pattern},\n        {subject},\n    )\n"
        )
    };
    put(&repo, "tools/old.py", split("\"a+\"", "text"))?;
    put(&repo, "tools/new.py", split("pattern", "text"))?;
    commit(&mut repo)?;

    put(&repo, "tools/old.py", split("\"a+\"", "text.strip()"))?;
    assert_own(&repo, &[old_line(1)], true)?;

    put(&repo, "tools/new.py", split("\"a+\"", "text"))?;
    assert_own(&repo, &[old_line(1), regex_at("tools/new.py", 4)], false)
}

#[test]
fn a_renamed_file_keeps_its_old_findings_and_only_its_new_line_blocks() -> Fine {
    let mut repo = ready("own-rename")?;
    put(&repo, "tools/staged.py", VALID)?;
    let moved = VALID.replace("valid", "accepts").replace("a+", "b+");
    put(&repo, "tools/plain.py", moved)?;
    commit(&mut repo)?;

    git(&repo.root, &["mv", "tools/staged.py", "tools/kept.py"])?;
    fs::rename(
        repo.root.join("tools/plain.py"),
        repo.root.join("tools/loose.py"),
    )?;
    assert_own(&repo, &[old_line(2)], true)?;

    repo.append(
        "tools/loose.py",
        "\ndef other(text):\n    return re.match(\"c+\", text)\n",
    )?;
    assert_own(&repo, &[old_line(2), regex_at("tools/loose.py", 7)], false)
}

#[test]
fn a_move_to_a_folder_where_the_rule_reads_the_file_makes_its_finding_new() -> Fine {
    let mut repo = ready("own-reached")?;
    put(&repo, "tests/match.py", VALID)?;
    commit(&mut repo)?;
    fs::create_dir_all(repo.root.join("tools"))?;
    git(&repo.root, &["mv", "tests/match.py", "tools/match.py"])?;
    assert_own(&repo, &[regex_at("tools/match.py", 4)], false)
}

#[test]
fn a_broken_part_with_an_added_line_blocks_and_an_older_broken_part_is_only_named() -> Fine {
    let mut repo = ready("own-unread")?;
    let path = ".github/workflows/build.yml";
    let good = "jobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: make\n";
    let broken = "jobs:\n  build:\n    runs-on: ubuntu-latest\n    steps: [\n      - run: make\n";
    put(&repo, path, good)?;
    put(
        &repo,
        "web/old.css",
        ".a {\n  color: ;;}}\n}\n.b {\n  top: 0;\n}\n",
    )?;
    commit(&mut repo)?;

    repo.edit(path, |_| broken.to_owned())?;
    assert_own(&repo, &[at(path, 4, "unread-syntax")], false)?;

    repo.edit(path, |_| good.to_owned())?;
    repo.append("web/old.css", ".c {\n  left: 0;\n}\n")?;
    let ran = check(&repo)?;
    let own = ran.own();
    assert_eq!(own.len(), 1, "{}", ran.said);
    assert!(
        own[0].starts_with("own-rules: web/old.css not fully read (line 1, column"),
        "{}",
        ran.said
    );
    assert!(own[0].ends_with("; a finding that needs this part can be missing"));
    assert_eq!(ran.result, Some(Outcome::Success));
    Ok(())
}

#[test]
fn a_broken_typescript_part_is_named_and_left_to_the_jobs_that_judge_the_file() -> Fine {
    let repo = ready("own-unread-ts")?;
    put(
        &repo,
        "packages/shared/src/broken.ts",
        "export const kept = 1;\nexport const lost = (;\n",
    )?;
    let ran = check(&repo)?;
    let own = ran.own();
    assert_eq!(own.len(), 1, "{}", ran.said);
    assert!(
        own[0].starts_with("own-rules: packages/shared/src/broken.ts not fully read (line 2, "),
        "{}",
        ran.said
    );
    assert!(!ran.passed, "{}", ran.said);
    assert_eq!(ran.result, Some(Outcome::Success));
    Ok(())
}

#[test]
fn a_changed_file_that_is_no_utf8_text_blocks_and_a_link_is_named() -> Fine {
    let mut repo = ready("own-unread-file")?;
    put(&repo, "tools/latin.py", b"NAME = '\xe9'\n")?;
    commit(&mut repo)?;
    put(&repo, "tools/latin.py", b"NAME = '\xe9t\xe9'\n")?;
    std::os::unix::fs::symlink("latin.py", repo.root.join("tools/link.py"))?;
    assert_own(
        &repo,
        &[
            at("tools/latin.py", 1, "unread-file"),
            "own-rules: tools/link.py is no regular file and was not read".to_owned(),
        ],
        false,
    )
}

#[test]
fn a_new_switch_off_in_the_shell_settings_blocks_and_an_old_one_is_counted() -> Fine {
    let mut repo = ready("own-settings")?;
    put(&repo, ".shellcheckrc", "disable=SC2086\n")?;
    commit(&mut repo)?;
    repo.append(".shellcheckrc", "# reason\n")?;
    assert_own(&repo, &[old_line(1)], true)?;
    repo.append(".shellcheckrc", "disable=SC2046\n")?;
    assert_own(
        &repo,
        &[old_line(1), at(".shellcheckrc", 3, "shellcheckrc-guard")],
        false,
    )
}

#[test]
fn the_evidence_names_each_rule_that_needs_the_screen_folders_of_the_project() -> Fine {
    use hard_eng::rules::{Context, Engine};
    let engine = Engine::embedded()?;
    let extensions = [
        "ts", "tsx", "js", "jsx", "py", "dart", "sh", "json", "arb", "html", "css", "yml", "rs",
        "swift",
    ];
    let folders = ["src", "tests", "e2e", ".github/workflows"];
    let paths: Vec<String> = folders
        .iter()
        .flat_map(|folder| extensions.map(|end| format!("{folder}/name.{end}")))
        .collect();
    let screens = Context {
        ui: true,
        ..Context::default()
    };
    let library = Context {
        library: true,
        ..screens
    };
    let mut unreached = engine.ids();
    unreached.retain(|id| {
        paths.iter().any(|path| {
            !engine.reads(id, path, Context::default())
                && (engine.reads(id, path, screens) || engine.reads(id, path, library))
        })
    });

    let repo = ready("own-not-read")?;
    put(&repo, PLANTED[1].path, PLANTED[1].good)?;
    let ran = check(&repo)?;
    assert_eq!(ran.result, Some(Outcome::Success), "{}", ran.said);
    let tree = ws::single_entry(&repo.records)?.ok_or("no records")?;
    let text = fs::read(tree.join("own-rules.evidence.json"))?;
    let evidence: Value = serde_json::from_slice(&text)?;
    let named: std::collections::BTreeSet<String> = evidence["rules_not_read"]
        .as_array()
        .ok_or("no list")?
        .iter()
        .filter(|one| one["why"] == "the project names no screen folders")
        .filter_map(|one| one["rule"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(named, unreached);
    Ok(())
}

fn listed(repo: &Repo) -> Result<Vec<String>, Box<dyn Error>> {
    let out = ws::hard_eng(&repo.root, &["jobs", "--base", &repo.base])?;
    let answer: Value = serde_json::from_slice(&out.stdout)?;
    Ok(answer["jobs"]
        .as_array()
        .ok_or("no job list")?
        .iter()
        .filter_map(|pair| pair["job"].as_str().map(str::to_owned))
        .collect())
}

fn weighed(said: &str) -> Result<usize, Box<dyn Error>> {
    let line = said
        .lines()
        .find(|line| line.contains(" passed here, "))
        .ok_or("no end line")?;
    let count = |word: &str| -> Result<usize, Box<dyn Error>> {
        let before = line.split(word).next().ok_or("no count")?;
        Ok(before.rsplit(' ').next().ok_or("no number")?.parse()?)
    };
    Ok(count(" passed here")? + count(" failed")? + count(" owed")?)
}

#[test]
fn the_job_list_check_and_the_line_of_verify_agree_for_each_pair_of_changed_files() -> Fine {
    let kinds = [
        ("packages/shared/src/more.ts", "export const more = 1;\n"),
        ("tools/more.py", "MORE = 1\n"),
        ("docs/more.md", "More\n"),
        (".shellcheckrc", "# more\n"),
    ];
    for mix in (1_usize..1 << kinds.len()).filter(|mix| mix.count_ones() < 3) {
        let mut repo = ready(&format!("own-mix-{mix}"))?;
        for (place, (path, body)) in kinds.iter().enumerate() {
            if mix & (1 << place) != 0 {
                put(&repo, path, body)?;
            }
        }
        if mix & 8 != 0 {
            put(&repo, "tools/gone.py", "")?;
            commit(&mut repo)?;
            fs::remove_file(repo.root.join("tools/gone.py"))?;
            for (place, (path, _)) in kinds.iter().enumerate() {
                if mix & (1 << place) != 0 {
                    repo.append(path, "\n")?;
                }
            }
        }
        let jobs = listed(&repo)?;
        let is_ruled = mix & 0b1011 != 0;
        assert_eq!(jobs.iter().any(|job| job == "own-rules"), is_ruled, "{mix}");
        let ran = check(&repo)?;
        assert_eq!(
            ran.result.is_some_and(|it| it != Outcome::Skipped),
            is_ruled,
            "{mix}: {}",
            ran.said
        );
        assert_eq!(weighed(&ran.said)?, jobs.len(), "{mix}: {}", ran.said);
        let verified = repo.run("verify")?;
        let said = text(&verified.stdout) + &text(&verified.stderr);
        assert_eq!(weighed(&said)?, jobs.len(), "{mix} {jobs:?}: {said}");
        assert!(!said.contains("own-rules ("), "{mix}: {said}");
    }
    Ok(())
}

#[test]
fn a_file_with_line_ends_that_git_does_not_count_has_no_old_finding() -> Fine {
    let mut repo = ready("own-line-ends")?;
    let settings = |code: &str| format!("# note\u{2028}disable={code}\nshell=bash\n");
    put(&repo, ".shellcheckrc", settings("SC2086"))?;
    commit(&mut repo)?;
    put(&repo, ".shellcheckrc", settings("SC2046"))?;
    assert_own(
        &repo,
        &[at(".shellcheckrc", 2, "shellcheckrc-guard")],
        false,
    )
}
