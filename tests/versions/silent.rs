use super::ground::{DAY, Fine, MIDNIGHT, READ, ground, said, stamp};
use super::ws::ready;
use serde_json::json;

/// No job reads the copy: the same files give the same bytes with none and with an overdue one.
#[test]
fn a_check_says_the_same_with_an_overdue_copy_and_with_none() -> Fine {
    let repo = ready("silent-check")?;
    repo.append("packages/shared/src/list.ts", "\nexport const more = 1;\n")?;
    repo.run("check")?;
    let before = repo.run("check")?;
    let results = || -> Result<Vec<_>, Box<dyn std::error::Error>> {
        let records = repo.records(&["js-format", "js-lint", "js-types", "own-rules"])?;
        Ok(records
            .into_values()
            .map(|one| (one.kind, one.result))
            .collect())
    };
    let records = results()?;
    assert_eq!(records.len(), 4, "{}", said(&before));
    let tools = ground("check-tools")?;
    for name in ["@types/bun", "typescript"] {
        let answer = json!({
            "name": name,
            "versions": ["99.0.0"],
            "dist-tags": { "latest": "99.0.0" },
            "time": { "99.0.0": stamp(MIDNIGHT - 90 * DAY) },
        });
        tools.answer(name, &answer.to_string())?;
    }
    let versions = |words: &[&str]| -> Result<_, Box<dyn std::error::Error>> {
        let mut command = tools.command(words, READ)?;
        command
            .env("XDG_DATA_HOME", &repo.xdg)
            .current_dir(&repo.root);
        Ok(command.output()?)
    };
    let refreshed = versions(&["refresh"])?;
    assert!(refreshed.status.success(), "{}", said(&refreshed));
    let told = versions(&[])?;
    assert_eq!(told.status.code(), Some(1), "{}", said(&told));
    assert!(said(&told).contains("overdue package"), "{}", said(&told));

    let after = repo.run("check")?;
    assert_eq!(after.status.code(), before.status.code());
    assert_eq!(said(&after), said(&before));
    assert_eq!(results()?, records);
    assert!(!said(&after).contains("overdue"), "{}", said(&after));
    Ok(())
}
