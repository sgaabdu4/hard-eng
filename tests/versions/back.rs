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

#[test]
fn what_a_person_writes_during_a_move_stays_and_is_named() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    for number in [1, 2] {
        let shop = shop(&format!("back-person-{number}"), &[("package.json", &root)])?;
        shop.refreshed()?;
        shop.before_bun(&format!(
            "if [ \"$1\" = install ]; then echo >> \"$here/starts\"; if [ $(wc -l < \"$here/starts\") = {number} ]; then sed -i '1s/{{/{{ \"description\": \"my work\",/' package.json; fi; fi"
        ))?;
        let out = shop.run(&["move"])?;
        let all = said(&out);
        assert_eq!(out.status.code(), Some(2), "{all}");
        let why = "another program changed package.json during it, so what stands there now stays";
        assert!(all.contains(why), "{number}: {all}");
        assert!(shop.read("package.json")?.contains("my work"), "{all}");
    }
    Ok(())
}

#[test]
fn each_file_that_a_person_changed_or_deleted_during_a_move_is_named() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let shop = shop("back-persons", &[("package.json", &root)])?;
    shop.own_lock("app", &one(r#""a": "^1.0.0""#))?;
    shop.refreshed()?;
    shop.before_bun(
        "if [ \"$1\" = install ] && [ ! -e \"$here/starts\" ]; then echo > \"$here/starts\"; top=$(git rev-parse --show-toplevel); echo >> \"$top/app/package.json\"; rm \"$top/package.json\"; exit 1; fi",
    )?;
    let out = shop.run(&["move"])?;
    let all = said(&out);
    assert_eq!(out.status.code(), Some(2), "{all}");
    let why = "another program changed app/package.json, package.json during it";
    assert!(all.contains(why), "{all}");
    assert!(shop.read("package.json").is_err(), "{all}");
    Ok(())
}

#[test]
fn a_signal_after_the_last_start_of_bun_leaves_no_change_without_a_word() -> Fine {
    let root = one(r#""a": "^1.0.0""#);
    let mut files: Vec<(String, &str)> = (0..1500)
        .map(|number| (format!("src/{number}.txt"), "text\n"))
        .collect();
    files.push(("package.json".to_owned(), &root));
    let files: Vec<(&str, &str)> = files.iter().map(|(file, text)| (&**file, *text)).collect();
    let shop = shop("back-late-signal", &files)?;
    shop.refreshed()?;
    shop.before_bun(
        "if [ \"$1\" = install ]; then echo >> \"$here/starts\"; if [ $(wc -l < \"$here/starts\") = 2 ]; then \"$here/real/bun\" \"$@\"; code=$?; setsid sh -c \"sleep $(cat \"$here/delay\"); kill -TERM $PPID\" >/dev/null 2>&1 & exit $code; fi; fi",
    )?;
    let mut count = 0;
    let delays = ["0.005", "0.015", "0.03", "0.001", "0.002", "0.003", "0.008"];
    for (at, delay) in delays.iter().cycle().take(28).enumerate() {
        if at >= 3 && count > 0 {
            break;
        }
        fs::write(shop.ground.tools.join("delay"), delay)?;
        let starts = shop.ground.tools.join("starts");
        if starts.exists() {
            fs::remove_file(starts)?;
        }
        let out = shop.run(&["move"])?;
        let all = said(&out);
        let is_moved = all.contains("moved package a");
        assert_eq!(is_moved, !shop.changed()?.is_empty(), "{delay}: {all}");
        count += usize::from(all.contains("interrupted"));
        shop.ground.git(&["checkout", "-q", "--", "."])?;
    }
    assert!(count > 0, "no signal came in time");
    Ok(())
}
