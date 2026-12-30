mod bump;
#[path = "version_only/bun.rs"]
mod bun;
#[path = "version_only/cargo.rs"]
mod cargo;
#[path = "version_only/dart.rs"]
mod dart;
#[path = "version_only/deno.rs"]
mod deno;
mod faults;
#[path = "version_only/forced.rs"]
mod forced;
#[path = "version_only/gone.rs"]
mod gone;
#[path = "version_only/hashes.rs"]
mod hashes;
#[path = "version_only/requirements.rs"]
mod requirements;
#[path = "version_only/run.rs"]
mod run;
mod scratch;
#[path = "version_only/sdk.rs"]
mod sdk;
#[path = "version_only/uv.rs"]
mod uv;
mod ws;

use hard_eng::git::Edit;
use hard_eng::version_only::number::{Version, fits};
use hard_eng::version_only::{Answer, File, judge};

/// One replacement in one file: the path, the old text and the new text.
pub type Swap = (&'static str, &'static str, &'static str);

pub struct Row {
    pub name: &'static str,
    pub swaps: Vec<Swap>,
    /// The moves for a yes, or the file and the reason for a no.
    pub wanted: Result<Vec<&'static str>, &'static str>,
}

pub fn yes(name: &'static str, swaps: &[Swap], moves: &[&'static str]) -> Row {
    Row {
        name,
        swaps: swaps.to_vec(),
        wanted: Ok(moves.to_vec()),
    }
}

pub fn no(name: &'static str, swaps: &[Swap], why: &'static str) -> Row {
    Row {
        name,
        swaps: swaps.to_vec(),
        wanted: Err(why),
    }
}

pub fn file(path: &str, before: &str, after: &str) -> File {
    File {
        edit: Edit {
            path: path.into(),
            is_plain: true,
            is_edit: true,
            lines: None,
        },
        before: before.into(),
        after: after.into(),
    }
}

/// Writes a short sign out as a digest: `«a1»` in hex for SHA-256, `‹a1›` in base64 for SHA-512.
pub fn full(text: &str) -> String {
    let mut found = String::new();
    let mut rest = text;
    while let Some((before, open, tail)) = ['«', '‹']
        .iter()
        .filter_map(|sign| rest.split_once(*sign).map(|(one, two)| (one, *sign, two)))
        .min_by_key(|(before, _, _)| before.len())
    {
        let close = if open == '«' { '»' } else { '›' };
        let (sign, after) = tail.split_once(close).unwrap_or((tail, ""));
        found.push_str(before);
        if open == '«' {
            let hex: String = sign.bytes().map(|byte| format!("{byte:02x}")).collect();
            found.extend(hex.chars().cycle().take(64));
        } else {
            found.extend(sign.chars().cycle().take(85));
            found.push_str("A==");
        }
        rest = after;
    }
    found + rest
}

fn said(answer: Answer) -> Result<Vec<String>, String> {
    match answer {
        Answer::Yes(moves) => Ok(moves.iter().map(ToString::to_string).collect()),
        Answer::No { file, why } => Err(format!("{file} {why}")),
    }
}

/// Judges each row and names every row with another answer than the wanted one. A file of the
/// project is a part of the change when a row edits it or when `always` names it.
pub fn judge_rows(project: &[(&str, &str)], always: &[&str], rows: Vec<Row>) {
    let mut wrong = Vec::new();
    for row in rows {
        let mut files = Vec::new();
        let mut used = 0;
        for (path, before) in project {
            let mut after = (*before).to_owned();
            for (_, old, new) in row.swaps.iter().filter(|(of, _, _)| of == path) {
                assert!(after.contains(old), "{}: no {old:?} in {path}", row.name);
                after = after.replacen(old, new, 1);
                used += 1;
            }
            let before = &full(before);
            let after = full(&after);
            if after != *before || always.contains(path) {
                files.push(file(path, before, &after));
            }
        }
        assert_eq!(used, row.swaps.len(), "{}: an unknown path", row.name);
        let got = said(judge(&files));
        let wanted = row
            .wanted
            .map(|moves| moves.into_iter().map(str::to_owned).collect::<Vec<_>>())
            .map_err(str::to_owned);
        if got != wanted {
            wrong.push(format!(
                "{}:\n  got    {got:?}\n  wanted {wanted:?}",
                row.name
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn versions_are_ordered_by_number_and_not_by_text() {
    let order = [
        "0.0.9",
        "0.0.10",
        "0.9.0",
        "1.0.0-1",
        "1.0.0-2",
        "1.0.0-10",
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.9.0",
        "1.10.0",
        "2.0.0",
        "10.0.0",
    ];
    for pair in order.windows(2) {
        let read = |text: &str| Version::read(text);
        assert!(read(pair[0]).is_some(), "{pair:?}");
        assert!(read(pair[0]) < read(pair[1]), "{pair:?}");
    }
    for text in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "v1.2.3",
        "01.2.3",
        "1.2.3-",
        "1.2.3-01",
        "1.2.3-a..b",
        "1.2.x",
        "1.2.+3",
        " 1.2.3",
        "1.2.3+a",
        "1.2.99999999999999999999",
        "latest",
        "1.2.3-é",
    ] {
        assert_eq!(Version::read(text), None, "{text:?}");
    }
}

#[test]
fn a_range_of_npm_holds_the_versions_that_npm_says() {
    let rows: &[(&str, &[&str], &[&str])] = &[
        ("1.2.3", &["1.2.3"], &["1.2.4", "1.2.2", "1.2.3-a"]),
        ("=1.2.3", &["1.2.3"], &["1.2.4"]),
        (
            "^1.2.3",
            &["1.2.3", "1.10.0"],
            &["1.2.2", "2.0.0", "2.0.0-a", "1.3.0-a"],
        ),
        ("^0.2.3", &["0.2.3", "0.2.9"], &["0.3.0", "0.2.2"]),
        ("^0.0.3", &["0.0.3"], &["0.0.4", "0.1.0"]),
        ("^0.0", &["0.0.9"], &["0.1.0"]),
        ("^0", &["0.9.9"], &["1.0.0"]),
        (
            "^1.2.3-b.2",
            &["1.2.3-b.3", "1.3.0"],
            &["1.2.3-b.1", "1.2.4-b.3"],
        ),
        ("~1.2.3", &["1.2.9"], &["1.3.0", "1.2.2"]),
        ("~1.2", &["1.2.0"], &["1.3.0"]),
        ("~1", &["1.9.0"], &["2.0.0"]),
        ("~> 1.2.3", &["1.2.9"], &["1.3.0"]),
        ("1.x", &["1.0.0", "1.9.0"], &["2.0.0", "0.9.0"]),
        ("1.2.*", &["1.2.7"], &["1.3.0"]),
        ("1", &["1.7.0"], &["2.0.0"]),
        ("*", &["0.0.1", "9.0.0"], &["1.0.0-a"]),
        ("", &["1.0.0"], &["1.0.0-a"]),
        (">=1.2", &["1.2.0", "3.0.0"], &["1.1.9"]),
        (">1.2", &["1.3.0"], &["1.2.9"]),
        ("<=1.2", &["1.2.9"], &["1.3.0"]),
        ("<1.2", &["1.1.9"], &["1.2.0", "1.2.0-a"]),
        (">= 1.0.0 < 2", &["1.5.0"], &["2.0.0", "0.9.0"]),
        ("1.2.3 - 2.3", &["1.2.3", "2.3.9"], &["2.4.0", "1.2.2"]),
        ("^5.0.0 || ^6.0.2", &["5.1.0", "6.0.2"], &["6.0.1", "7.0.0"]),
    ];
    for (range, inside, outside) in rows {
        for (texts, wanted) in [(inside, true), (outside, false)] {
            for text in *texts {
                let version = Version::read(text);
                let got = version.and_then(|version| fits(range, &version));
                assert_eq!(got, Some(wanted), "{range:?} {text}");
            }
        }
    }
    for range in [
        "latest",
        "workspace:*",
        "1.2.3.4",
        ">",
        "^ ^1.0.0",
        ">*",
        "1.x.3",
        "git+ssh://a",
    ] {
        let version = Version::read("1.0.0");
        assert_eq!(version.and_then(|one| fits(range, &one)), None, "{range:?}");
    }
}

#[test]
fn a_file_that_is_no_edited_package_file_makes_a_no() {
    let (old, new) = (
        r#"{"dependencies":{"alpha":"1.0.0"}}"#,
        r#"{"dependencies":{"alpha":"1.1.0"}}"#,
    );
    let good = file("package.json", old, new);
    assert_eq!(
        said(judge(std::slice::from_ref(&good))),
        Ok(vec!["package.json: alpha 1.0.0 -> 1.1.0".into()])
    );
    assert_eq!(said(judge(&[])), Err(". no file changes".into()));
    let other = "is no package file or lock file that the program can judge";
    for path in [
        "src/a.ts",
        ".github/dependabot.yml",
        "node_modules/a/package.json",
        "package-lock.json",
        "yarn.lock",
        "bun.lockb",
        "bunfig.toml",
        "README.md",
        "my-package.json",
    ] {
        let more = file(path, old, new);
        let got = said(judge(&[good.clone(), more]));
        assert_eq!(got, Err(format!("{path} {other}")));
    }
    let mut added = good.clone();
    added.edit.is_edit = false;
    let got = said(judge(&[good.clone(), added]));
    let why = "package.json is added, deleted or has another mode";
    assert_eq!(got, Err(why.into()));
    let mut link = good.clone();
    link.edit.is_plain = false;
    assert_eq!(
        said(judge(&[link])),
        Err("package.json is no regular file".into())
    );
}
