//! What a move that fails gives back.
use super::ground::{Fine, said, text};
use super::moves::one;
use super::registry::shop;
use std::fs;
use std::time::{Duration, SystemTime};

#[test]
fn a_file_that_a_failed_move_changed_and_did_not_name_is_told() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("back-other", &[("package.json", &root)])?;
    shop.own_lock("other", &one(r#""open": "^1.0.0""#))?;
    shop.refreshed()?;
    // This Bun writes into the lock of another folder, and fails.
    shop.before_bun("case \"$PWD $1\" in */other\\ install) echo >> ../bun.lock; exit 1;; esac")?;
    let told = "a move failed and left bun.lock changed";
    let out = shop.run(&["move", "open"])?;
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    assert!(said(&out).contains(told), "{}", said(&out));
    shop.ground.git(&["reset", "-q", "--hard"])?;

    // Here `a` moves first, so the lock is not as committed before `open` fails.
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    assert!(said(&out).contains(told), "{}", said(&out));
    assert!(!text(&out.stdout).contains("git add"), "{}", said(&out));
    Ok(())
}

#[test]
fn a_file_that_cannot_be_given_back_keeps_no_other_file_from_it() -> Fine {
    let root = one(r#""open": "^1.0.0""#);
    let shop = shop("back-all", &[("package.json", &root)])?;
    shop.own_lock("app", &one(r#""a": "^1.0.0""#))?;
    shop.refreshed()?;
    let lock = shop.read("bun.lock")?;
    // A folder in the place of the file is an error for each user.
    shop.before_bun(
        "[ \"$1\" = install ] && { echo >> bun.lock; rm app/package.json; mkdir app/package.json; exit 1; }",
    )?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(2), "{}", said(&out));
    assert!(
        said(&out).contains("a move failed, and app/package.json cannot be written"),
        "{}",
        said(&out)
    );
    assert_eq!(shop.read("package.json")?, root);
    assert_eq!(shop.read("bun.lock")?, lock);
    Ok(())
}

#[test]
fn a_file_that_did_not_change_is_not_written_again() -> Fine {
    let root = one(r#""broken": "^1.0.0""#);
    let shop = shop("back-same", &[("package.json", &root)])?;
    shop.own_lock("app", &one(r#""wide": "1.x""#))?;
    shop.refreshed()?;
    let file = shop.ground.root.join("app/package.json");
    let long_ago = SystemTime::now() - Duration::from_secs(86_400);
    fs::File::options()
        .write(true)
        .open(&file)?
        .set_modified(long_ago)?;
    let before = fs::metadata(&file)?.modified()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(1), "{}", said(&out));
    assert_eq!(shop.read("package.json")?, root);
    assert!(shop.changed()?.is_empty());
    assert_eq!(fs::metadata(&file)?.modified()?, before);
    Ok(())
}
