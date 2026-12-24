mod command;
mod scratch;
mod support;

use std::error::Error;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

const BEFORE: &str = r#"[{"id": 1, "name": "a", "price": 1.10}, {"id": 2, "name": "b", "price": 2}, {"id": "x-3", "name": "private", "price": 3}]"#;

fn folder(name: &str, before: &str, after: &str, ids: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    support::write(&root, "before.json", before)?;
    support::write(&root, "after.json", after)?;
    support::write(&root, "ids.txt", ids)?;
    Ok(root)
}

fn rows(root: &Path, more: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let out = command::program()?
        .args(["rows", "--ids", "ids.txt", "--before", "before.json"])
        .args(more)
        .current_dir(root)
        .output()?;
    let text = [out.stdout, out.stderr].concat();
    Ok((out.status.code(), String::from_utf8(text)?))
}

const AFTER: [&str; 2] = ["--after", "after.json"];

#[test]
fn a_change_of_the_listed_rows_alone_passes() -> Tested {
    let after = r#"{"id": 1, "name": "A", "price": 1.10}
{"id": 2, "name": "b", "price": 2}
"#;
    let root = folder("rows-clean", BEFORE, after, "1\nx-3\n\n")?;
    let (code, text) = rows(&root, &AFTER)?;
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(
        text,
        "2 rows changed (0 new, 1 gone), and each one is in the list. The file before.json holds them as they were.\n"
    );
    Ok(())
}

#[test]
fn a_changed_added_or_deleted_row_outside_the_list_fails_with_its_undo() -> Tested {
    let after = r#"[{"id": 1, "name": "A", "price": 1.10}, {"id": 2, "name": "B", "price": 2, "note": "private"}, {"id": 4, "name": "d", "price": 4}]"#;
    let root = folder("rows-outside", BEFORE, after, "1\n")?;
    let (code, text) = rows(&root, &AFTER)?;
    assert_eq!(code, Some(1), "{text}");
    for line in [
        "row 2 is not in the list and changed. Undo: put back name, note",
        "row 4 is not in the list and is new. Undo: delete it",
        "row x-3 is not in the list and is gone. Undo: add it again",
        "3 rows outside the list changed",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains("private"), "{text}");
    Ok(())
}

#[test]
fn a_listed_row_that_did_not_change_is_named() -> Tested {
    let root = folder("rows-same", BEFORE, BEFORE, "1\n2\n")?;
    let (code, text) = rows(&root, &AFTER)?;
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("2 rows of the list did not change: 1, 2"),
        "{text}"
    );
    Ok(())
}

#[test]
fn without_the_rows_after_it_counts_the_listed_rows() -> Tested {
    let root = folder("rows-dry", BEFORE, "", "1\n2\n")?;
    let (code, text) = rows(&root, &[])?;
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(text, "2 of 3 rows are in the list.\n");
    support::write(&root, "ids.txt", "1\n9\n")?;
    for more in [&[][..], &["--after", "before.json"]] {
        let (code, text) = rows(&root, more)?;
        assert_eq!(code, Some(1), "{text}");
        assert!(text.contains("no file holds row 9 of the list"), "{text}");
    }
    Ok(())
}

#[test]
fn a_number_is_compared_digit_by_digit() -> Tested {
    let before = r#"[{"id": 1, "sum": 0.10000000000000000001}, {"id": 7}]"#;
    let after = r#"[{"id": 1, "sum": 0.10000000000000000002}, {"id": 7}]"#;
    let root = folder("rows-digits", before, after, "7\n")?;
    let (_, text) = rows(&root, &AFTER)?;
    assert!(
        text.contains("row 1 is not in the list and changed. Undo: put back sum"),
        "{text}"
    );
    Ok(())
}

#[test]
fn a_file_that_cannot_be_read_as_rows_is_never_a_pass() -> Tested {
    for (at, (before, ids, part)) in [
        ("[{\"name\": \"a\"}]", "1\n", "a row has no id"),
        ("[{\"id\": null}]", "1\n", "a row has no id"),
        (
            "[{\"id\": 1}, {\"id\": 1}]",
            "1\n",
            "row 1 stands two times",
        ),
        (
            "[{\"id\": 1, \"a\": 1, \"a\": 2}]",
            "1\n",
            "a stands two times",
        ),
        ("{\"rows\": [{\"id\": 1}]}", "1\n", "a row has no id"),
        ("[1]", "1\n", "a row is no object"),
        ("[\"private\"]", "1\n", "a row is no object"),
        ("", "1\n", "before.json is empty"),
        ("[]", "1\n", "before.json holds no row"),
        ("[{\"id\": 1}] x", "1\n", "before.json"),
        (BEFORE, "\n", "ids.txt names no row"),
    ]
    .into_iter()
    .enumerate()
    {
        let root = folder(&format!("rows-bad-{at}"), before, BEFORE, ids)?;
        let (code, text) = rows(&root, &AFTER)?;
        assert_eq!(code, Some(1), "{before}: {text}");
        assert!(text.contains(part), "{before}: {text}");
        assert!(!text.contains("private"), "{text}");
    }
    let root = folder("rows-empty-after", BEFORE, "\n", "1\n2\nx-3\n")?;
    let (code, text) = rows(&root, &AFTER)?;
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("after.json is empty"), "{text}");
    let (code, text) = rows(Path::new("/"), &["--other"])?;
    assert_eq!(code, Some(2), "{text}");
    Ok(())
}
