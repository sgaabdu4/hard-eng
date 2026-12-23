mod scratch;
mod ws;

use hard_eng::record::Outcome;
use serde_json::Value;
use std::error::Error;
use std::fs;
use ws::{Repo, ready, text};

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
