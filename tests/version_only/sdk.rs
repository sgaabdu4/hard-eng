use super::{file, said};
use hard_eng::version_only::judge;

const SETTINGS: &str = r#"{ "schema_version": 1, "flutter": "3.47.9", "deploy_units": [] }"#;
const FVM: &str = "{\"flutter\": \"3.47.9\"}\n";
const DEPLOY: &str =
    "jobs:\n  a:\n    steps:\n      - run: flutter build web # 3.47.9\n      - run: other 3.47.9\n";

/// What the command says for the settings and one file beside them, each with one text put in place of another.
fn told(settings: (&str, &str), beside: (&str, &str, (&str, &str))) -> Result<Vec<String>, String> {
    let (path, text, (from, to)) = beside;
    said(judge(&[
        file(
            "app/hard-eng.json",
            SETTINGS,
            &SETTINGS.replace(settings.0, settings.1),
        ),
        file(path, text, &text.replace(from, to)),
    ]))
}

#[test]
fn a_new_sdk_version_with_the_files_that_name_it_only_moves_a_version() {
    let up = ("3.47.9", "3.50.4");
    let moved = |file: &str| format!("{file}: flutter 3.47.9 -> 3.50.4");
    for (path, text, swap) in [
        ("app/.fvmrc", FVM, up),
        (
            "app/.tool-versions",
            "flutter 3.47.9-stable\nnode 3.47.9\n",
            ("flutter 3.47.9", "flutter 3.50.4"),
        ),
        (
            ".github/workflows/deploy.yml",
            DEPLOY,
            ("web # 3.47.9", "web # 3.50.4"),
        ),
        (
            ".github/workflows/image.yml",
            "steps:\n  - uses: a/flutter@0123 # 3.47.9\n  - uses: docker://a/flutter:3.47.9\n",
            ("flutter:3.47.9", "flutter:3.50.4"),
        ),
    ] {
        let wanted = vec![moved("app/hard-eng.json"), moved(path)];
        assert_eq!(told(up, (path, text, swap)), Ok(wanted), "{path}");
    }
}

#[test]
fn another_change_beside_a_new_sdk_version_makes_a_no() {
    let up = ("3.47.9", "3.50.4");
    let settings = "app/hard-eng.json";
    let workflow = ".github/workflows/deploy.yml";
    let follower = "changes more than the version of an SDK that hard-eng.json moves too";
    let action = "changes more than the version of an action";
    for (settings_swap, beside, wanted) in [
        (
            ("3.47.9", "3.41.0"),
            ("app/.fvmrc", FVM, up),
            format!("{settings} flutter does not move to a higher version, 3.47.9 to 3.41.0"),
        ),
        (
            ("\"3.47.9\"", "\"stable\""),
            ("app/.fvmrc", FVM, up),
            format!("{settings} changes flutter in more than its exact version"),
        ),
        (
            ("\"flutter\": \"3.47.9\", ", ""),
            ("app/.fvmrc", FVM, up),
            format!("{settings} changes flutter in more than its exact version"),
        ),
        (
            ("9\", \"deploy_units\": []", "10\", \"deploy_units\": [1]"),
            ("app/.fvmrc", FVM, up),
            format!("{settings} changes more than the version of the SDK"),
        ),
        (
            ("3.47.9", "3.47.9"),
            ("app/.fvmrc", FVM, up),
            format!("app/.fvmrc {follower}"),
        ),
        (
            up,
            ("app/.fvmrc", FVM, ("3.47.9", "3.50.3")),
            format!("app/.fvmrc {follower}"),
        ),
        (
            up,
            ("app/.fvmrc", FVM, ("3.47.9\"", "3.50.4\", \"more\": 1")),
            format!("app/.fvmrc {follower}"),
        ),
        (
            up,
            ("web/.fvmrc", FVM, up),
            format!("web/.fvmrc {follower}"),
        ),
        (up, (workflow, DEPLOY, up), format!("{workflow} {action}")),
        (
            up,
            (workflow, DEPLOY, ("web # 3.47.9", "ios # 3.50.4")),
            format!("{workflow} {action}"),
        ),
    ] {
        assert_eq!(told(settings_swap, beside), Err(wanted));
    }
}
