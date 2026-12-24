use super::scratch::scratch;
use hard_eng::versions::rule::Known;
use hard_eng::versions::store::{Copy, Stored, read, save};
use std::error::Error;
use std::fs;

fn copy() -> Copy {
    let known = Known {
        latest: Some("1.1.0".into()),
        releases: [("1.0.0".into(), Some(5)), ("1.1.0".into(), None)].into(),
        judged: ["1.0.0".into(), "1.1.0".into()].into(),
        faults: [("1.0.0".into(), ["GHSA-1".into()].into())].into(),
        malware: ["1.0.0".into()].into(),
        commits: [("v1.0.0".into(), "1".repeat(40))].into(),
    };
    Copy {
        read: 1_798_126_200,
        no_faults: Some("there is no list".into()),
        names: [
            ("package a".into(), Ok(known)),
            (
                "package b".into(),
                Err("the registry gave no answer".into()),
            ),
        ]
        .into(),
    }
}

#[test]
fn a_copy_comes_back_whole_and_the_newest_one_counts() -> Result<(), Box<dyn Error>> {
    let file = scratch("versions-copy")?.join("versions/one.json");
    assert_eq!(read(&file), Stored::None);
    save(&file, &copy())?;
    assert_eq!(read(&file), Stored::Copy(copy()));
    let newer = Copy {
        read: 1_798_126_201,
        ..copy()
    };
    save(&file, &newer)?;
    assert_eq!(read(&file), Stored::Copy(newer));
    assert_eq!(fs::read_dir(file.parent().ok_or("no folder")?)?.count(), 1);
    Ok(())
}

#[test]
fn a_copy_that_was_changed_or_cut_is_damaged() -> Result<(), Box<dyn Error>> {
    let file = scratch("versions-copy-damaged")?.join("one.json");
    save(&file, &copy())?;
    let whole = fs::read_to_string(&file)?;
    let cut = whole.chars().take(whole.len() / 2).collect();
    for (case, text) in [
        ("a date", whole.replacen("1798126200", "1798126201", 1)),
        ("a release", whole.replacen("1.1.0", "1.1.1", 1)),
        ("cut", cut),
        ("empty", String::new()),
        ("another form", "{}".into()),
    ] {
        assert_ne!(text, whole, "{case}");
        fs::write(&file, text)?;
        assert!(matches!(read(&file), Stored::Damaged(_)), "{case}");
    }
    fs::write(&file, whole)?;
    assert_eq!(read(&file), Stored::Copy(copy()));
    Ok(())
}
