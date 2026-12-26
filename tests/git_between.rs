mod commits;
mod own;
mod program_file;
mod scratch;
mod sealed;

use commits::{Commits, File, git_starts};
use hard_eng::git::{
    Between, Change, GitError, MergeBaseError, added_between, added_lines, merge_base,
};
use hard_eng::review::Place;
use scratch::scratch;
use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

const BAD_IDS: [&str; 14] = [
    "",
    "HEAD",
    "c1",
    "--all",
    "0123456789abcdef0123456789abcdef0123456",
    "0123456789abcdef0123456789abcdef012345678",
    "0123456789ABCDEF0123456789ABCDEF01234567",
    "0123456789abcdef0123456789abcdef0123456 ",
    "0123456789abcdef0123456789abcdef0123456g",
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcde",
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0",
    "0123456789abcdef0123456789abcdef0123456/",
    "0123456789abcdef0123456789abcdef0123456:",
    "0123456789abcdef0123456789abcdef0123456`",
];

#[test]
fn the_merge_base_is_the_one_shared_commit_or_an_error_with_its_reason()
-> Result<(), Box<dyn Error>> {
    for format in ["sha1", "sha256"] {
        let root = scratch(&format!("merge-base-{format}"))?;
        let mut commits = Commits::new(&root, format)?;
        let first = commits.add(&[], &[]);
        let main = commits.add(&[first], &[]);
        let work = commits.add(&[first], &[]);
        let later = commits.add(&[work], &[]);
        let other = commits.add(&[], &[]);
        let cross = commits.add(&[main, work], &[]);
        let crossed = commits.add(&[work, main], &[]);
        let ids = commits.ids()?;
        let id = |place: usize| ids[place].as_str();
        for (row, a, b, wanted) in [
            ("two branches", main, later, Ok(id(first).to_owned())),
            ("an older commit", work, later, Ok(id(work).to_owned())),
            ("the same commit", later, later, Ok(id(later).to_owned())),
            ("no shared commit", main, other, Err(MergeBaseError::None)),
            (
                "two shared commits",
                cross,
                crossed,
                Err(MergeBaseError::Several),
            ),
        ] {
            assert_eq!(merge_base(&root, id(a), id(b)), wanted, "{format}: {row}");
            assert_eq!(merge_base(&root, id(b), id(a)), wanted, "{format}: {row}");
        }
        for bad in BAD_IDS {
            let refused = Err(MergeBaseError::BadCommit);
            assert_eq!(merge_base(&root, bad, id(main)), refused, "{bad}");
            assert_eq!(merge_base(&root, id(main), bad), refused, "{bad}");
        }
        let lost = "1".repeat(id(main).len());
        for (a, b) in [(lost.as_str(), id(main)), (id(main), lost.as_str())] {
            let error = merge_base(&root, a, b);
            assert!(matches!(error, Err(MergeBaseError::Git(_))), "{error:?}");
        }
    }
    Ok(())
}

fn lines(added: &[(u32, &str)]) -> Between {
    Between::Added(
        added
            .iter()
            .map(|(line, text)| (*line, text.to_string()))
            .collect(),
    )
}

const PLAIN: &str = "100644";
const LINK: &str = "120000";
const MODULE: &str = "160000";
const MODULE_1: &[u8] = b"1111111111111111111111111111111111111111";
const MODULE_2: &[u8] = b"2222222222222222222222222222222222222222";

/// One row: the name, the file before, the file after, and what the reader must say.
type Row = (
    &'static str,
    Option<(&'static str, &'static [u8])>,
    Option<(&'static str, &'static [u8])>,
    Between,
);

fn rows() -> Vec<Row> {
    let one = Some((PLAIN, &b"one\ntwo\nthree\n"[..]));
    vec![
        (
            "added",
            None,
            one,
            lines(&[(1, "one"), (2, "two"), (3, "three")]),
        ),
        ("added-empty", None, Some((PLAIN, b"")), lines(&[])),
        ("deleted", one, None, Between::Deleted),
        ("deleted-link", Some((LINK, b"a")), None, Between::Deleted),
        (
            "edited-first",
            one,
            Some((PLAIN, b"1\ntwo\nthree\n")),
            lines(&[(1, "1")]),
        ),
        (
            "edited-last",
            one,
            Some((PLAIN, b"one\ntwo\n3")),
            lines(&[(3, "3")]),
        ),
        (
            "moved-down",
            one,
            Some((PLAIN, b"new\none\ntwo\nnext\nthree\n")),
            lines(&[(1, "new"), (4, "next")]),
        ),
        ("shorter", one, Some((PLAIN, b"three\n")), lines(&[])),
        (
            "mode",
            one,
            Some(("100755", b"one\ntwo\nthree\n")),
            lines(&[]),
        ),
        (
            "line-ends",
            one,
            Some((PLAIN, b"one\r\ntwo\r\n3\r\n")),
            lines(&[(3, "3")]),
        ),
        ("link-added", None, Some((LINK, b"added")), Between::Unknown),
        (
            "link-edited",
            Some((LINK, b"a")),
            Some((LINK, b"b")),
            Between::Unknown,
        ),
        (
            "file-to-link",
            one,
            Some((LINK, b"added")),
            Between::Unknown,
        ),
        (
            "link-to-file",
            Some((LINK, b"a\n")),
            Some((PLAIN, b"a\n")),
            lines(&[(1, "a")]),
        ),
        (
            "module-added",
            None,
            Some((MODULE, MODULE_1)),
            Between::Unknown,
        ),
        (
            "module-edited",
            Some((MODULE, MODULE_1)),
            Some((MODULE, MODULE_2)),
            Between::Unknown,
        ),
        (
            "not-text-now",
            one,
            Some((PLAIN, b"one\n\xff\n")),
            Between::Unknown,
        ),
        (
            "not-text-before",
            Some((PLAIN, b"\xff\n")),
            one,
            Between::Unknown,
        ),
        (
            "null-now",
            one,
            Some((PLAIN, b"one\n\0\n")),
            Between::Unknown,
        ),
        (
            "null-before",
            Some((PLAIN, b"one\n\0\n")),
            one,
            Between::Unknown,
        ),
    ]
}

fn side(rows: &[Row], after: bool) -> Vec<File<'_>> {
    let files = rows.iter().filter_map(|(name, before, now, _)| {
        let (mode, bytes) = if after { *now } else { *before }?;
        Some((mode, name.as_bytes(), bytes))
    });
    let same: File = (PLAIN, b"same", b"same\n");
    files.chain([same]).collect()
}

fn wanted(rows: Vec<Row>) -> BTreeMap<String, Between> {
    rows.into_iter()
        .map(|(name, _, _, wanted)| (name.to_string(), wanted))
        .collect()
}

#[test]
fn each_file_between_two_commits_has_its_added_lines_or_is_deleted_or_unknown()
-> Result<(), Box<dyn Error>> {
    let root = scratch("between-files")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let before = commits.add(&[], &side(&rows(), false));
    let after = commits.add(&[], &side(&rows(), true));
    let ids = commits.ids()?;
    let found = added_between(&root, &ids[before], &ids[after])?;
    assert_eq!(found, wanted(rows()));
    assert_eq!(found.len(), 20);
    assert_eq!(
        added_between(&root, &ids[after], &ids[after])?,
        BTreeMap::new()
    );
    Ok(())
}

#[test]
fn a_commit_is_named_by_its_whole_id() -> Result<(), Box<dyn Error>> {
    let root = scratch("between-ids")?;
    let mut commits = Commits::new(&root, "sha256")?;
    commits.add(&[], &[]);
    commits.add(&[], &[(PLAIN, b"a", b"1\n")]);
    let ids = commits.ids()?;
    assert_eq!(ids[1].len(), 64);
    let added = BTreeMap::from([("a".to_string(), lines(&[(1, "1")]))]);
    assert_eq!(added_between(&root, &ids[0], &ids[1])?, added);
    let refused = GitError("a commit is named by 40 or 64 lower-case hex digits".into());
    for bad in BAD_IDS {
        for (from, to) in [(bad, ids[1].as_str()), (ids[1].as_str(), bad)] {
            assert_eq!(
                added_between(&root, from, to),
                Err(refused.clone()),
                "{bad}"
            );
        }
    }
    assert!(added_between(&root, &ids[0], &"1".repeat(64)).is_err());
    Ok(())
}

#[test]
fn the_names_start_at_the_top_of_the_repository_whatever_a_setting_says()
-> Result<(), Box<dyn Error>> {
    let top = scratch("between-top")?;
    let mut commits = Commits::new(&top, "sha1")?;
    commits.add(&[], &[(PLAIN, b"old", b"a\nb\nc\n")]);
    let files: [File; 3] = [
        (MODULE, b"module", MODULE_1),
        (PLAIN, b"new", b"a\nb\nc\n"),
        (PLAIN, b"app/in", b"1\n"),
    ];
    commits.add(&[], &files);
    let ids = commits.ids()?;
    let app = top.join("app");
    std::fs::create_dir(&app)?;
    for (setting, value) in [
        ("diff.relative", "true"),
        ("diff.renames", "true"),
        ("diff.ignoreSubmodules", "all"),
    ] {
        let set = hard_eng::work::tool_command(Path::new("git"), &top)
            .args(["config", setting, value])
            .status()?;
        assert!(set.success());
    }
    let found = added_between(&app, &ids[0], &ids[1])?;
    let new = lines(&[(1, "a"), (2, "b"), (3, "c")]);
    assert_eq!(
        found,
        BTreeMap::from([
            ("app/in".to_string(), lines(&[(1, "1")])),
            ("module".to_string(), Between::Unknown),
            ("new".to_string(), new),
            ("old".to_string(), Between::Deleted),
        ])
    );
    Ok(())
}

fn decoded(name: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = name.bytes();
    let mut found = vec![];
    while let Some(byte) = bytes.next() {
        found.push(if byte == b'%' {
            let pair = [bytes.next().ok_or("cut")?, bytes.next().ok_or("cut")?];
            u8::from_str_radix(std::str::from_utf8(&pair)?, 16)?
        } else {
            byte
        });
    }
    Ok(found)
}

/// The plain path set without the percent sign, which starts an encoded byte.
const KEPT: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789 ._-+@~#=,()[]{}!$&'";

#[test]
fn each_byte_of_a_file_name_has_one_plain_form_that_reads_back() -> Result<(), Box<dyn Error>> {
    let mut names = vec![b"a%20b".to_vec(), b"a b".to_vec(), b"  ".to_vec()];
    for byte in (1..=u8::MAX).filter(|byte| *byte != b'/') {
        for (before, after) in [
            ("only/", ""),
            ("", "first"),
            ("last", ""),
            ("mid", "dle"),
            ("x/", "/y"),
        ] {
            let name = [before.as_bytes(), &[byte], after.as_bytes()].concat();
            let dot = byte == b'.' && matches!(before, "only/" | "x/");
            if !dot {
                names.push(name);
            }
        }
    }
    let root = scratch("between-names")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let files: Vec<File> = names
        .iter()
        .map(|name| (PLAIN, &name[..], &b""[..]))
        .collect();
    commits.add(&[], &files);
    commits.add(&[], &[]);
    let ids = commits.ids()?;
    let found = added_between(&root, &ids[0], &ids[1])?;
    let mut read = vec![];
    for name in found.keys() {
        Place::new(name.clone(), None).map_err(|fault| format!("{name}: {fault}"))?;
        read.push(decoded(name)?);
    }
    read.sort();
    names.sort();
    assert_eq!(read, names);
    assert_eq!(names.len(), 254 * 5 - 2 + 3);
    for byte in (1..=u8::MAX).filter(|byte| *byte != b'/') {
        let kept = KEPT.as_bytes().contains(&byte);
        let plain = if kept {
            format!("mid{}dle", char::from(byte))
        } else {
            format!("mid%{byte:02X}dle")
        };
        assert!(found.contains_key(&plain), "{plain}");
    }
    for (plain, kept) in [
        ("mid%2Edle", false),
        ("mid%dle", false),
        ("mid.dle", true),
        ("mid dle", true),
        ("mid'dle", true),
        ("mid%25dle", true),
        ("mid%3Adle", true),
        ("mid%5Cdle", true),
        ("mid%0Adle", true),
        ("mid%FFdle", true),
        ("%20first", true),
        ("last%20", true),
        ("only/%20", true),
        ("x/%20/y", true),
        ("%20%20", true),
        ("a%2520b", true),
        ("a b", true),
    ] {
        assert_eq!(found.contains_key(plain), kept, "{plain}");
    }
    Ok(())
}

#[test]
fn a_line_counts_as_added_exactly_when_added_lines_says_so() -> Result<(), Box<dyn Error>> {
    let mut texts = vec![String::new(), "x".into(), "y".into()];
    let ends = ["x\n", "y\n", "x\r\n"];
    for first in ends {
        texts.push(first.into());
        texts.extend(ends.map(|second| format!("{first}{second}")));
    }
    let mut pairs = vec![];
    for before in &texts {
        for after in texts.iter().filter(|after| *after != before) {
            pairs.push((format!("f{}", pairs.len()), before, after));
        }
    }
    assert_eq!(pairs.len(), 15 * 14);
    let root = scratch("between-same-compare")?;
    let mut commits = Commits::new(&root, "sha1")?;
    let old = pairs
        .iter()
        .map(|(name, before, _)| (PLAIN, name.as_bytes(), before.as_bytes()));
    commits.add(&[], &old.collect::<Vec<_>>());
    let new = pairs
        .iter()
        .map(|(name, _, after)| (PLAIN, name.as_bytes(), after.as_bytes()));
    commits.add(&[], &new.collect::<Vec<_>>());
    let ids = commits.ids()?;
    let filled = hard_eng::work::tool_command(Path::new("git"), &root)
        .args(["read-tree", "-u", "--reset", &ids[1]])
        .status()?;
    assert!(filled.success());
    let changes: Vec<Change> = pairs
        .iter()
        .map(|(path, _, _)| Change {
            path: path.clone(),
            deleted: false,
        })
        .collect();
    let mut wanted: BTreeMap<String, Vec<(u32, String)>> = pairs
        .iter()
        .map(|(name, _, _)| (name.clone(), vec![]))
        .collect();
    let added = added_lines(&root, &ids[0], &changes)?;
    assert!(added.unknown.is_empty());
    for line in added.lines {
        wanted
            .entry(line.path)
            .or_default()
            .push((line.line, line.text));
    }
    let wanted: BTreeMap<String, Between> = wanted
        .into_iter()
        .map(|(path, lines)| (path, Between::Added(lines)))
        .collect();
    assert_eq!(added_between(&root, &ids[0], &ids[1])?, wanted);
    Ok(())
}

#[test]
fn the_readers_start_git_once_and_then_once_for_each_text_that_they_compare()
-> Result<(), Box<dyn Error>> {
    if let Some(root) = std::env::var_os("BETWEEN_ROOT") {
        let id = |name| std::env::var(name);
        let (before, after) = (id("BETWEEN_BEFORE")?, id("BETWEEN_AFTER")?);
        let root = Path::new(&root);
        merge_base(root, &before, &after).map_err(|error| format!("{error:?}"))?;
        added_between(root, &before, &after)?;
        return Ok(());
    }
    let dir = scratch("between-starts")?;
    let root = dir.join("repo");
    let mut commits = Commits::new(&root, "sha1")?;
    let before = commits.add(&[], &side(&rows(), false));
    let after = commits.add(&[before], &side(&rows(), true));
    let ids = commits.ids()?;
    let starts = git_starts(
        "the_readers_start_git_once_and_then_once_for_each_text_that_they_compare",
        &dir,
        &[
            ("BETWEEN_ROOT", &hard_eng::git::shown(&root)),
            ("BETWEEN_BEFORE", &ids[before]),
            ("BETWEEN_AFTER", &ids[after]),
        ],
    )?;
    let count = |word: &str| starts.iter().filter(|start| start.contains(word)).count();
    let edited = 10;
    let new = 3;
    assert_eq!(count(" cat-file blob "), 2 * edited + new);
    let once = ["rev-parse ", " merge-base ", " diff "].map(count);
    assert_eq!(once, [1, 1, 1]);
    assert_eq!(starts.len(), 3 + 2 * edited + new);
    Ok(())
}
