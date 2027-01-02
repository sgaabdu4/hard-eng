mod bare;
mod command;
mod scratch;

use bare::{Project, Tested};
use std::error::Error;
use std::fs;

const LOCAL: &str = "environments/local.json";
const STAGING: &str = "environments/staging.json";
const LIVE: &str = "environments/production.json";
const DEPLOY: &str = ".github/workflows/deploy.yml";
const LOCAL_TEXT: &str = r#"{"apiUrl": "http://127.0.0.1:54321", "map": {"style": "day", "zoom": 3}, "sentry": {"dsn": null, "environment": "local"}}"#;
const STAGING_TEXT: &str = r#"{"apiUrl": "https://staging.example.com", "map": {"style": "day", "zoom": 3}, "sentry": {"dsn": "https://abc123@o1.ingest.sentry.io/11", "environment": "staging"}}"#;
const LIVE_TEXT: &str = r#"{"apiUrl": "https://app.example.com", "map": {"style": "day", "zoom": 3}, "sentry": {"dsn": "https://abc456@o1.ingest.sentry.io/12", "environment": "production"}}"#;
const DEPLOYS: &str = "on:\n  push:\n    branches: [main]\npermissions: {}\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    timeout-minutes: 5\n    environment: production\n    steps:\n      - run: ./deploy.sh\n";
const GOOD: [(&str, &str); 3] = [
    (LOCAL, LOCAL_TEXT),
    (STAGING, STAGING_TEXT),
    (LIVE, LIVE_TEXT),
];

/// The findings of these rules as `file rule`, and the lines of the job.
fn judged(project: &Project) -> Result<(Vec<String>, String), Box<dyn Error>> {
    let said = project.check()?;
    let is_own = |rule: &str| rule.starts_with("settings-") || rule == "error-tracker";
    let found = said
        .lines()
        .filter_map(|line| line.strip_suffix(" (own-rules)"))
        .filter_map(|line| line.split_once(": ")?.0.split_once(":1 "))
        .filter(|(_, rule)| is_own(rule))
        .map(|(file, rule)| format!("{file} {rule}"))
        .collect();
    let notes: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("own-rules: "))
        .collect();
    Ok((found, notes.join("\n")))
}

/// Writes one file on the good base, and compares what the job says about it.
fn told(
    project: &Project,
    path: &str,
    text: &str,
    wanted: &[&str],
    words: &[&str],
) -> Result<String, Box<dyn Error>> {
    project.clean()?;
    project.write(path, text)?;
    let (found, notes) = judged(project)?;
    assert_eq!(found, wanted, "{path} {text}\n{notes}");
    for word in words {
        assert!(notes.contains(word), "{path} {text}\n{word}\n{notes}");
    }
    Ok(notes)
}

fn says(project: &Project, path: &str, text: &str, wanted: &[&str], words: &[&str]) -> Tested {
    told(project, path, text, wanted, words).map(drop)
}

#[test]
fn a_setting_that_was_forgotten_for_live_stops_the_change() -> Tested {
    let project = Project::new("settings-missing", &GOOD)?;
    let more = STAGING_TEXT.replace(
        r#""zoom": 3"#,
        r#""zoom": 3, "tiles": {"kind": "hidden-word-1", "size": 9}"#,
    );
    let notes = told(
        &project,
        STAGING,
        &more,
        &[
            "environments/local.json settings-missing",
            "environments/production.json settings-missing",
        ],
        &[
            "own-rules: environments/production.json: lacks a setting that another environment has: map.tiles.kind, map.tiles.size",
        ],
    )?;
    assert!(!notes.contains("hidden-word-1"));
    says(&project, STAGING, &format!("{STAGING_TEXT}\n"), &[], &[])?;
    let odd = STAGING_TEXT.replace(r#""zoom": 3"#, r#""zoom": "3""#);
    says(
        &project,
        STAGING,
        &odd,
        &["environments/production.json settings-type"],
        &["local a number, production a number, staging a text): map.zoom"],
    )
}

#[test]
fn an_old_gap_stops_nothing_and_a_new_one_beside_it_does() -> Tested {
    let live = LIVE_TEXT.replace(r#""zoom": 3"#, r#""other": 1"#);
    let project = Project::new(
        "settings-old",
        &[(LOCAL, LOCAL_TEXT), (STAGING, STAGING_TEXT), (LIVE, &live)],
    )?;
    let (kept, notes) = {
        project.write(STAGING, &format!("{STAGING_TEXT}\n"))?;
        judged(&project)?
    };
    assert!(kept.is_empty(), "{kept:?}\n{notes}");
    assert!(notes.contains("old finding"), "{notes}");
    let more = STAGING_TEXT.replace(r#""zoom": 3"#, r#""zoom": 3, "tiles": true"#);
    says(
        &project,
        STAGING,
        &more,
        &[
            "environments/local.json settings-missing",
            "environments/production.json settings-missing",
        ],
        &["environments/production.json: lacks a setting that another environment has: map.tiles"],
    )
}

#[test]
fn each_hosted_environment_needs_its_error_tracker() -> Tested {
    let project = Project::new("settings-tracker", &GOOD)?;
    let empty = LIVE_TEXT.replace(r#""https://abc456@o1.ingest.sentry.io/12""#, "\"off\"");
    let tracker = "environments/production.json error-tracker";
    says(
        &project,
        LIVE,
        &empty,
        &[tracker],
        &["`environment` set to \"production\" beside it: sentry.dsn"],
    )?;
    let named = LIVE_TEXT.replace(r#""environment": "production""#, r#""environment": "live""#);
    says(&project, LIVE, &named, &[tracker], &["sentry.dsn"])?;
    let slash = LIVE_TEXT.replace("sentry.io/12", "sentry.io/12/");
    says(
        &project,
        LIVE,
        &slash,
        &[tracker],
        &["no slash at the end: sentry.dsn"],
    )?;
    let sends = LOCAL_TEXT.replace("null", r#""https://abc@o1.ingest.sentry.io/9""#);
    let local = "environments/local.json error-tracker";
    says(
        &project,
        LOCAL,
        &sends,
        &[local],
        &["sends no errors: sentry.dsn"],
    )
}

#[test]
fn a_project_that_deploys_needs_the_settings_and_the_error_tracker() -> Tested {
    let project = Project::new("settings-deploys", &[])?;
    let all = [
        ".github/workflows/deploy.yml error-tracker",
        "environments/local.json settings-file",
        "environments/production.json settings-file",
    ];
    let words = ["the job `ship` deploys to production, so environments/production.json needs"];
    let missing = [
        words[0],
        "null for a service that has none here",
        "It holds the open settings of production",
    ];
    says(&project, DEPLOY, DEPLOYS, &all, &missing)?;
    let named = DEPLOYS.replace(
        "environment: production",
        "environment:\n      name: ${{ github.ref == 'refs/heads/production' && 'staging' || 'preview' }}",
    );
    let (found, notes) = {
        project.clean()?;
        project.write(DEPLOY, &named)?;
        judged(&project)?
    };
    assert!(notes.contains("deploys to staging"), "{notes}");
    assert!(
        !notes.contains("deploys to production"),
        "{found:?}\n{notes}"
    );
    let notary = DEPLOYS
        .replace("    environment: production\n", "")
        .replace("./deploy.sh", "xcrun notarytool submit a.dmg --wait");
    says(&project, DEPLOY, &notary, &all, &words)?;
    says(
        &project,
        DEPLOY,
        &DEPLOYS.replace("environment: production", "environment: preview"),
        &[],
        &[],
    )?;
    says(
        &project,
        "wrangler.toml",
        "name = \"a\"\n",
        &[
            "environments/local.json settings-file",
            "environments/production.json settings-file",
            "wrangler.toml error-tracker",
        ],
        &[],
    )?;
    says(
        &project,
        "tests/app/wrangler.toml",
        "name = \"a\"\n",
        &[],
        &[],
    )?;
    says(
        &project,
        "appwrite.config.json",
        "{\"projectId\": \"a\"}\n",
        &[],
        &[],
    )?;
    let gitlab = "stages: [ship]\nship:\n  stage: ship\n  environment: {name: production}\n  script: [./deploy.sh]\n";
    project.clean()?;
    project.write(".gitlab-ci.yml", gitlab)?;
    let (_, notes) = judged(&project)?;
    assert!(
        notes.contains(".gitlab-ci.yml: the job `ship` deploys to production"),
        "{notes}"
    );
    Ok(())
}

#[test]
fn a_deploy_that_the_base_has_stops_no_change() -> Tested {
    let project = Project::new("settings-deploy-old", &[(DEPLOY, DEPLOYS)])?;
    says(
        &project,
        DEPLOY,
        &DEPLOYS.replace("minutes: 5", "minutes: 6"),
        &[],
        &["old findings"],
    )
}

#[test]
fn production_shares_no_place_with_another_environment() -> Tested {
    let project = Project::new("settings-shared", &GOOD)?;
    let shared = "environments/production.json settings-shared";
    let url = LIVE_TEXT.replace(
        "https://app.example.com",
        "https://STAGING.example.com:443/",
    );
    let notes = told(
        &project,
        LIVE,
        &url,
        &[shared],
        &["production.json: has one value with environments/staging.json: apiUrl"],
    )?;
    assert!(!notes.contains("staging.example.com"));
    for (live, staging, local, is_shared) in [
        (
            r#""a": "https://x.supabase.co""#,
            r#""a": "x.supabase.co""#,
            r#""a": "x""#,
            true,
        ),
        (
            r#""projectId": "one""#,
            r#""projectId": "one""#,
            r#""projectId": "two""#,
            true,
        ),
        (
            r#""projectId": 7"#,
            r#""projectId": 7"#,
            r#""projectId": 8"#,
            true,
        ),
        (
            r#""style": "one""#,
            r#""style": "one""#,
            r#""style": "one""#,
            false,
        ),
        (
            r#""s": {"endpoint": "https://c.example.com/v1", "projectId": "a"}"#,
            r#""s": {"endpoint": "https://c.example.com/v1", "projectId": "b"}"#,
            r#""s": {"endpoint": "http://localhost/v1", "projectId": "c"}"#,
            false,
        ),
        (
            r#""s": {"endpoint": "https://c.example.com/v1", "region": "a"}"#,
            r#""s": {"endpoint": "https://c.example.com/v1", "region": "b"}"#,
            r#""s": {"endpoint": "http://localhost/v1", "region": "c"}"#,
            true,
        ),
    ] {
        project.clean()?;
        for (path, text, more) in [
            (LIVE, LIVE_TEXT, live),
            (STAGING, STAGING_TEXT, staging),
            (LOCAL, LOCAL_TEXT, local),
        ] {
            project.write(path, &text.replacen('{', &format!("{{{more}, "), 1))?;
        }
        let (found, notes) = judged(&project)?;
        assert_eq!(
            found.iter().any(|one| one == shared),
            is_shared,
            "{live}\n{notes}"
        );
        assert!(is_shared || found.is_empty(), "{live}\n{notes}");
    }
    Ok(())
}

/// Each value stands under a name of its own in all three files, so that only the value is judged.
#[test]
fn a_hosted_value_can_work_and_is_no_secret() -> Tested {
    let project = Project::new("settings-value", &GOOD)?;
    let token = ["sk_", "live_", "hidden0hidden0hidden0"].concat();
    let with_password = ["https://user:", "hiddenword@db.example.com/a"].concat();
    let (value, secret) = ("settings-value", "settings-secret");
    for (name, text, rule) in [
        ("title", "", Some(value)),
        ("title", "TODO", Some(value)),
        ("title", "your_title", Some(value)),
        ("page", "https://<name>.example.com", Some(value)),
        ("page", "http://localhost:3000/a", Some(value)),
        ("page", "http://127.1/a", Some(value)),
        ("page", "https:/app.example.com", Some(value)),
        ("page", "https://app.example.com:99999", Some(value)),
        ("apiHost", "localhost", Some(value)),
        ("apiHost", "app.example.com:0", Some(value)),
        ("payKey", "pk_test_abc", Some(value)),
        ("page", with_password.as_str(), Some(secret)),
        ("payKey", token.as_str(), Some(secret)),
        ("apiKey", "abc", Some(secret)),
        ("dbPassword", "abc", Some(secret)),
        ("sessionToken", "abc", Some(secret)),
        ("passwordMinLength", "8", None),
        ("maxTokens", "80", None),
        ("firebaseApiKey", "abc", None),
        ("supabasePublishableKey", "sb_publishable_abc", None),
        ("page", "https://app.example.com/{id}", None),
        ("mail", "mailto:help@example.com", None),
        ("version", "1.2.3", None),
    ] {
        project.clean()?;
        for (path, base, more) in [
            (LIVE, LIVE_TEXT, text),
            (STAGING, STAGING_TEXT, "1"),
            (LOCAL, LOCAL_TEXT, "2"),
        ] {
            project.write(
                path,
                &base.replacen('{', &format!("{{\"{name}\": \"{more}\", "), 1),
            )?;
        }
        let (found, notes) = judged(&project)?;
        let live: Vec<&str> = found
            .iter()
            .filter_map(|one| one.strip_prefix("environments/production.json "))
            .collect();
        assert_eq!(
            live,
            rule.into_iter().collect::<Vec<_>>(),
            "{name} {text}\n{notes}"
        );
        assert!(
            rule.is_none() || notes.contains(&format!(": {name}")),
            "{name}\n{notes}"
        );
        assert!(!notes.contains("hidden"), "{notes}");
    }
    Ok(())
}

#[test]
fn the_folder_holds_one_plain_file_for_each_environment() -> Tested {
    let project = Project::new("settings-file", &GOOD)?;
    let one = |path: &str| format!("{path} settings-file");
    for (path, text, words) in [
        (LIVE, "{\"a\": 1, \"a\": 2}", "one name stands twice"),
        (LIVE, "{\"a\": 1,}", "is not JSON"),
        (LIVE, "[]", "holds no JSON object"),
        (LIVE, "{}", "holds no setting"),
        ("environments/Live.json", LIVE_TEXT, "other signs"),
        ("environments/live.yaml", "a: 1\n", "holds only such files"),
        ("environments/eu/live.json", "{}", "holds only such files"),
        (".env.staging", "A=1\n", "beside environments/"),
        ("app/.env.local", "A=1\n", "the settings of one machine"),
    ] {
        says(&project, path, text, &[&one(path)], &[words])?;
    }
    for path in [
        "environments/schema.json",
        "environments/a.schema.json",
        ".env.example",
    ] {
        says(&project, path, "{}\n", &[], &[])?;
    }
    project.clean()?;
    fs::remove_file(project.root.join(LIVE))?;
    let (found, notes) = judged(&project)?;
    assert_eq!(found, [one(LIVE)], "{notes}");
    assert!(notes.contains("`environments` of hard-eng.json"), "{notes}");
    project.write(
        "hard-eng.json",
        "{\"schema_version\": 1, \"environments\": [\"local\", \"staging\"]}\n",
    )?;
    let (found, notes) = judged(&project)?;
    assert!(found.is_empty(), "{notes}");
    project.write(LIVE, LIVE_TEXT)?;
    let (found, notes) = judged(&project)?;
    assert_eq!(found, [one(LIVE)], "{notes}");
    assert!(notes.contains("is not in the list"), "{notes}");
    Ok(())
}

/// Other tools have a folder with this name too.
#[test]
fn a_folder_of_another_tool_is_left_alone() -> Tested {
    let project = Project::new(
        "settings-other",
        &[("environments/live/main.tf", "a = 1\n")],
    )?;
    says(&project, "environments/live/main.tf", "a = 2\n", &[], &[])?;
    says(&project, ".env.staging", "A=1\n", &[], &[])
}

const ONE_BACKEND: &str = r#"{"apiUrl": "https://api.example.com"}"#;
const NO_BACKEND: &str = r#"{"apiUrl": null}"#;

fn tracked(dsn: &str, tag: &str) -> String {
    ONE_BACKEND.replace(
        '}',
        &format!(r#", "sentry": {{"dsn": "{dsn}", "environment": "{tag}"}}}}"#),
    )
}

/// Writes these files on the base, and compares what the job says about them.
fn changed(
    project: &Project,
    files: &[(&str, &str)],
    wanted: &[&str],
) -> Result<String, Box<dyn Error>> {
    project.clean()?;
    for (path, text) in files {
        project.write(path, text)?;
    }
    let (found, notes) = judged(project)?;
    assert_eq!(found, wanted, "{files:?}\n{notes}");
    Ok(notes)
}

#[test]
fn a_project_with_one_backend_and_no_tracker_can_write_its_settings() -> Tested {
    let project = Project::new("settings-one-backend", &[(DEPLOY, DEPLOYS)])?;
    let with_tracker = tracked("https://abc456@o1.ingest.sentry.io/12", "production");
    let own_machine = r#"{"apiUrl": "http://127.0.0.1:8000"}"#;
    for files in [
        &[(LOCAL, NO_BACKEND), (LIVE, ONE_BACKEND)][..],
        &[(LIVE, ONE_BACKEND)],
        &[(LOCAL, NO_BACKEND)],
    ] {
        let notes = changed(&project, files, &[])?;
        assert!(notes.contains("old finding"), "{files:?}\n{notes}");
    }
    let names_tracker = r#"{"apiUrl": null, "sentry": {"dsn": null, "environment": "local"}}"#;
    changed(
        &project,
        &[(LOCAL, names_tracker), (LIVE, &with_tracker)],
        &[],
    )?;
    changed(&project, &[(LOCAL, own_machine), (LIVE, ONE_BACKEND)], &[])?;
    let project = Project::new(
        "settings-one-backend-good",
        &[(DEPLOY, DEPLOYS), GOOD[0], GOOD[1], GOOD[2]],
    )?;
    changed(&project, &[(LIVE, &format!("{LIVE_TEXT}\n"))], &[])?;
    Ok(())
}

#[test]
fn an_old_missing_tracker_covers_no_other_fault_of_the_file() -> Tested {
    let live = "environments/production.json error-tracker";
    let deploy = ".github/workflows/deploy.yml error-tracker";
    let dsn = "https://abc456@o1.ingest.sentry.io/12";
    let untracked = LIVE_TEXT.replace(r#""https://abc456@o1.ingest.sentry.io/12""#, "null");

    let project = Project::new("settings-cause", &[(DEPLOY, DEPLOYS)])?;
    let slash = tracked(&format!("{dsn}/"), "production");
    changed(&project, &[(LIVE, &slash)], &[live])?;
    changed(&project, &[(LIVE, &tracked(dsn, "live"))], &[live])?;
    changed(
        &project,
        &[(STAGING, ONE_BACKEND)],
        &["environments/staging.json error-tracker"],
    )?;
    let notes = changed(
        &project,
        &[(LOCAL, ONE_BACKEND), (LIVE, ONE_BACKEND)],
        &["environments/production.json settings-shared"],
    )?;
    assert!(
        notes.contains("Write null in environments/local.json"),
        "{notes}"
    );

    let project = Project::new(
        "settings-cause-good",
        &[(DEPLOY, DEPLOYS), GOOD[0], GOOD[1], GOOD[2]],
    )?;
    let empty = "environments/production.json settings-value";
    changed(&project, &[(LIVE, &untracked)], &[deploy, live, empty])?;

    let project = Project::new("settings-cause-new", &[])?;
    changed(
        &project,
        &[(DEPLOY, DEPLOYS), (LIVE, ONE_BACKEND)],
        &[deploy, "environments/local.json settings-file", live],
    )?;

    let project = Project::new(
        "settings-cause-deploy",
        &[GOOD[0], GOOD[1], (LIVE, &untracked)],
    )?;
    changed(&project, &[(DEPLOY, DEPLOYS)], &[deploy])?;

    // Errors that arrive under a wrong name still arrive, until a change takes the address away.
    for (name, faulty) in [
        ("settings-cause-tag", tracked(dsn, "live")),
        ("settings-cause-slash", slash),
    ] {
        let project = Project::new(
            name,
            &[(DEPLOY, DEPLOYS), GOOD[0], GOOD[1], (LIVE, &faulty)],
        )?;
        changed(&project, &[(LIVE, &untracked)], &[live, empty])?;
    }
    Ok(())
}

#[test]
fn a_live_value_typed_into_code_is_named() -> Tested {
    let url = "https://app.example.com";
    let dsn = "https://abc456@o1.ingest.sentry.io/12";
    let old = format!("export const API = \"{url}\";\n");
    let local = LOCAL_TEXT.replacen(
        '{',
        r#"{"only": "https://dev.example.net", "third": "https://api.vendor.example.net", "#,
        1,
    );
    let live = LIVE_TEXT.replacen(
        '{',
        r#"{"host": "db.example.org", "word": "production-only", "third": "https://api.vendor.example.net", "#,
        1,
    );
    let project = Project::new(
        "settings-typed",
        &[
            (LOCAL, &local),
            (STAGING, STAGING_TEXT),
            (LIVE, &live),
            ("src/old.ts", &old),
        ],
    )?;
    let named = |line: u32, key: &str, file: &str| {
        Some(format!(
            "src/bad.ts:{line} live-value: types the live value {key} of {file}; read it from the settings instead."
        ))
    };
    for (path, text, wanted) in [
        ("src/bad.ts", old.clone(), named(1, "apiUrl", LIVE)),
        (
            "src/bad.ts",
            format!("\nfetch(`{dsn}`);\n"),
            named(2, "sentry.dsn", LIVE),
        ),
        (
            "src/bad.ts",
            "const h = 'db.example.org';\n".to_owned(),
            named(1, "host", LIVE),
        ),
        (
            "src/bad.ts",
            "const s = \"https://staging.example.com\";\n".to_owned(),
            named(1, "apiUrl", STAGING),
        ),
        (
            "src/bad.ts",
            format!("// was \"{url}\"\nconst a = \"{url}/v1\";\n"),
            None,
        ),
        (
            "src/bad.ts",
            "const w = \"production-only\";\n".to_owned(),
            None,
        ),
        (
            "src/bad.ts",
            "const d = \"https://dev.example.net\";\n".to_owned(),
            None,
        ),
        (
            "src/bad.py",
            format!("a = \"\"\"{url}\"\"\"\n"),
            Some("src/bad.py:1 live-value".to_owned()),
        ),
        (
            "src/bad.py",
            format!("a = '''\n{url}\n'''\n"),
            Some("src/bad.py:2 live-value".to_owned()),
        ),
        (
            "src/bad.ts",
            format!("const a = `\n  {url}\n`;\n"),
            Some("src/bad.ts:2 live-value".to_owned()),
        ),
        (
            "src/bad.py",
            format!("a = \"\"\"\nSee {url} for more.\n\"\"\"\n"),
            None,
        ),
        // A local settings file holds it too, so it is no live value.
        (
            "src/bad.ts",
            "const v = \"https://api.vendor.example.net\";\n".to_owned(),
            None,
        ),
        ("tests/bad.ts", old.clone(), None),
        ("src/bad.test.ts", old.clone(), None),
        ("src/bad.ts", format!("// @generated\n{old}"), None),
        ("src/old.ts", format!("{old}export const B = 1;\n"), None),
    ] {
        project.clean()?;
        project.write(path, &text)?;
        let said = project.check()?;
        match wanted {
            Some(wanted) => assert!(said.contains(&wanted), "{path} {text}\n{said}"),
            None => assert!(!said.contains("live-value"), "{path} {text}\n{said}"),
        }
        assert!(!said.contains("abc456"), "{said}");
    }
    Ok(())
}

#[test]
fn a_read_of_the_environment_outside_the_settings_files_is_named() -> Tested {
    let owners =
        r#"{"schema_version": 1, "settings_owners": ["src/settings.ts", "src/settings/"]}"#;
    let read = "export const key = process.env.KEY;\n";
    let project = Project::new(
        "env-reads",
        &[("hard-eng.json", owners), ("src/old.ts", read)],
    )?;
    let named = |path: &str, line: u32| {
        Some(format!(
            "{path}:{line} settings-read: reads an environment variable outside the settings files (settings_owners in hard-eng.json); read it through them."
        ))
    };
    for (path, text, line) in [
        ("src/bad.ts", read, Some(1)),
        (
            "src/bad.ts",
            "\nconst a = `${import.meta.env.KEY}`;\n",
            Some(2),
        ),
        ("src/bad.ts", "const a = Deno.env.get(\"KEY\");\n", Some(1)),
        ("src/bad.js", "const a = Bun.env.KEY;\n", Some(1)),
        ("src/bad.tsx", "const a = process?.env;\n", Some(1)),
        (
            "src/bad.py",
            "import os\nKEY = os.environ[\"KEY\"]\n",
            Some(2),
        ),
        (
            "src/bad.py",
            "import os\nKEY = os.getenv(\"KEY\")\n",
            Some(2),
        ),
        (
            "lib/bad.dart",
            "final a = Platform.environment['KEY'];\n",
            Some(1),
        ),
        (
            "lib/bad.dart",
            "const a = String.fromEnvironment('KEY');\n",
            Some(1),
        ),
        (
            "lib/bad.dart",
            "const a = bool.fromEnvironment('KEY');\nconst b = 1;\n",
            Some(1),
        ),
        (
            "lib/bad.dart",
            "void f() {\n  print(int.fromEnvironment('KEY'));\n}\n",
            Some(2),
        ),
        ("src/bad.js", "const a = process[\"env\"].KEY;\n", Some(1)),
        ("src/bad.ts", "const a = process['env'];\n", Some(1)),
        ("src/bad.ts", "const { argv, env } = process;\n", Some(1)),
        (
            "src/bad.ts",
            "import { env } from \"node:process\";\n",
            Some(1),
        ),
        (
            "src/bad.js",
            "import { env as e } from 'process';\n",
            Some(1),
        ),
        (
            "src/bad.py",
            "from os import getenv\nKEY = getenv(\"KEY\")\n",
            Some(2),
        ),
        (
            "src/bad.py",
            "from os import (path, environ)\nKEY = environ[\"KEY\"]\n",
            Some(2),
        ),
        (
            "src/bad.py",
            "from os import environ\nKEY = environ.get(\"KEY\")\n",
            Some(2),
        ),
        (
            "src/bad.py",
            "from os import path\nenviron = {\"a\": path.sep}\nKEY = environ[\"a\"]\n",
            None,
        ),
        (
            "src/bad.py",
            "from os import (\n    path,\n    getenv as read,\n    environ,\n)\nKEY = environ[\"KEY\"]\n",
            Some(6),
        ),
        (
            "src/bad.py",
            "from os import *\nKEY = getenv(\"KEY\")\n",
            Some(2),
        ),
        (
            "src/bad.py",
            "from os import *\nKEY = environ[\"KEY\"]\n",
            Some(2),
        ),
        (
            "src/bad.py",
            "from os import path, \\\n    getenv\nKEY = getenv(\"KEY\")\n",
            Some(3),
        ),
        (
            "src/bad.py",
            "from app import getenv\nKEY = getenv(\"KEY\")\n",
            None,
        ),
        (
            "src/bad.ts",
            "const { env } = config;\nimport { env } from \"./env\";\n",
            None,
        ),
        (
            "src/bad.ts",
            "// const { env } = process\nconst a = 'process[\"env\"]';\n",
            None,
        ),
        (
            "src/bad.ts",
            "// process.env\nconst a = \"process.env\"; /* Deno.env */\n",
            None,
        ),
        ("src/bad.py", "# os.environ\nA = \"os.getenv\"\n", None),
        ("src/settings.ts", read, None),
        ("src/settings/server.ts", read, None),
        ("tests/bad.ts", read, None),
        ("src/bad.test.ts", read, None),
        ("vite.config.ts", read, None),
        (
            "src/bad.ts",
            "// @generated\nconst a = process.env.KEY;\n",
            None,
        ),
        (
            "src/old.ts",
            "export const key = process.env.KEY;\nexport const B = 1;\n",
            None,
        ),
    ] {
        project.clean()?;
        project.write(path, text)?;
        match line.and_then(|line| named(path, line)) {
            // A program that does not know settings_owners judges nothing: this assert tells it.
            Some(wanted) => {
                let said = project.said()?;
                assert!(said.contains(&wanted), "{path} {text}\n{said}");
            }
            None => {
                let said = project.check()?;
                assert!(!said.contains("settings-read"), "{path} {text}\n{said}");
            }
        }
    }
    project.clean()?;
    project.write(
        "hard-eng.json",
        &owners.replace("src/settings.ts", "src/bad.ts"),
    )?;
    project.write("src/bad.ts", read)?;
    let said = project.check()?;
    let wanted = named("src/bad.ts", 1).ok_or("no line")?;
    assert!(said.contains(&wanted), "{said}");
    let project = Project::new(
        "env-reads-broken",
        &[("hard-eng.json", r#"{"settings_owners": "src/settings.ts"}"#)],
    )?;
    project.write("hard-eng.json", owners)?;
    project.write("src/bad.ts", read)?;
    let said = project.check()?;
    assert!(!said.contains("settings-read"), "{said}");
    let project = Project::new(
        "env-reads-none",
        &[("hard-eng.json", r#"{"schema_version": 1}"#)],
    )?;
    project.write("src/bad.ts", read)?;
    let said = project.check()?;
    assert!(!said.contains("settings-read"), "{said}");
    Ok(())
}
