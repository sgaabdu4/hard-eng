//! The release age that the project asks for in its Bun settings.
use super::ground::{DAY, Fine, Ground, MIDNIGHT, READ, project, said};
use super::moves::one;
use super::registry::shop;

fn settings(age: &str, excludes: &str) -> String {
    format!("[install]\nminimumReleaseAge = {age}\nminimumReleaseAgeExcludes = [{excludes}]\n")
}

fn known_at(ground: &Ground, age: u64) -> Result<(), Box<dyn std::error::Error>> {
    let releases = [
        ("1.0.0", MIDNIGHT - 90 * DAY),
        ("1.1.0", MIDNIGHT - age * DAY),
    ];
    ground.answers("late", "1.1.0", &releases)?;
    ground.refresh()?;
    Ok(())
}

fn line_of(ground: &Ground) -> Result<(String, Option<i32>), Box<dyn std::error::Error>> {
    let out = ground.run(&[], READ)?;
    let line = said(&out).lines().next().unwrap_or_default().to_owned();
    Ok((line, out.status.code()))
}

#[test]
fn a_longer_age_of_the_project_is_waited_for_and_a_shorter_one_is_not_used() -> Fine {
    let ground = project("age", &[("late", "1.0.0")])?;
    let month = settings("2592000", "");
    let known: [(&str, u64, &str, &str, i32); 11] = [
        (&month, 10, "soon", "due from 2027-01-13", 0),
        (&month, 30, "due", "due since 2026-12-24", 0),
        (&month, 33, "due", "due since 2026-12-21", 0),
        (&month, 34, "overdue", "due since 2026-12-20", 1),
        (&settings("60", ""), 2, "soon", "due from 2026-12-25", 0),
        (&settings("60", ""), 3, "due", "due since 2026-12-24", 0),
        (
            &settings("2592000", "\"late\""),
            10,
            "overdue",
            "due since 2026-12-17",
            1,
        ),
        (
            &settings("2592000", "\"late@1.1.0\""),
            10,
            "overdue",
            "since",
            1,
        ),
        (
            &settings("2592000", "\"late@1.2.0\""),
            10,
            "soon",
            "from",
            0,
        ),
        ("[test]\n", 10, "overdue", "due since 2026-12-17", 1),
        (&settings("1e300", ""), 10, "soon", "due from ", 0),
    ];
    let mut last = None;
    for (text, age, word, day, code) in known {
        ground.write("bunfig.toml", text)?;
        if last != Some(age) {
            known_at(&ground, age)?;
            last = Some(age);
        }
        let (line, own) = line_of(&ground)?;
        assert!(
            line.starts_with(&format!("{word} package late")),
            "{text}: {line}"
        );
        assert!(line.contains(day), "{text}: {line}");
        assert_eq!(own, Some(code), "{text}: {line}");
    }
    ground.write("bunfig.toml", &settings("\"a month\"", ""))?;
    let (line, code) = line_of(&ground)?;
    assert!(
        line.starts_with(
            "not known package late in package.json: bunfig.toml cannot be read: minimumReleaseAge"
        ),
        "{line}"
    );
    assert_eq!(code, Some(0));
    Ok(())
}

#[test]
fn a_move_waits_for_the_age_of_the_project_also_below_the_moved_package() -> Fine {
    // `a` has a known fault, so it waits for no more than three days.
    let root = one(r#""a": "^1.0.0", "deep": "^1.0.0", "open": "^1.0.0""#);
    let shop = shop("age-move", &[("package.json", &root)])?;
    let days = (20 * DAY).to_string();
    shop.ground.write("bunfig.toml", &settings(&days, ""))?;
    shop.ground.commit("age")?;
    shop.refreshed()?;
    let out = shop.run(&["move"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let moved = root
        .replace(r#""deep": "^1.0.0""#, r#""deep": "^2.0.0""#)
        .replace(r#""a": "^1.0.0""#, r#""a": "^2.0.0""#);
    assert_eq!(shop.read("package.json")?, moved);
    let lock = shop.read("bun.lock")?;
    assert!(lock.contains("low@1.1.0"), "{lock}");
    assert!(!lock.contains("low@1.2.0"), "{lock}");
    shop.ground.git(&["reset", "-q", "--hard"])?;

    // The project lets `open` go before its own age, and three days stay.
    shop.ground
        .write("bunfig.toml", &settings(&days, "\"open\""))?;
    shop.ground.commit("exclude")?;
    let out = shop.run(&["move", "open"])?;
    assert_eq!(out.status.code(), Some(0), "{}", said(&out));
    let moved = root.replace(r#""open": "^1.0.0""#, r#""open": "^1.1.0""#);
    assert_eq!(shop.read("package.json")?, moved);
    assert!(shop.read("bun.lock")?.contains("open@1.1.0"));
    Ok(())
}
