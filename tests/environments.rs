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

const WORKER: &str = "apps/web/wrangler.jsonc";
/// The top level is the live site, as the routes say.
const WORKER_TEXT: &str = r#"{
  // The live site.
  "name": "shop",
  "routes": [{ "pattern": "shop.example.com", "custom_domain": true }],
  "vars": { "APPWRITE_ENDPOINT": "https://data.example.com/v1", "APPWRITE_PROJECT_ID": "liveproject", "COLOUR": "red" },
  "d1_databases": [{ "binding": "DB", "database_id": "0a1b2c3d-0000-4000-8000-00000000000a" }],
  "env": {
    "develop": {
      "routes": [],
      "vars": { "APPWRITE_ENDPOINT": "https://data.example.com/v1", "APPWRITE_PROJECT_ID": "testproject", "COLOUR": "red" },
      "d1_databases": [{ "binding": "DB", "database_id": "0a1b2c3d-0000-4000-8000-00000000000b" }]
    }
  }
}"#;

#[test]
fn a_test_site_of_a_worker_has_no_database_of_the_live_site() -> Tested {
    let project = Project::new("settings-worker", &[(WORKER, WORKER_TEXT)])?;
    let shared = "apps/web/wrangler.jsonc settings-shared";
    let fault = WORKER_TEXT.replace("testproject", "liveproject");
    let words = ["env.develop.vars.APPWRITE_PROJECT_ID", "Next step"];
    let notes = told(&project, WORKER, &fault, &[shared], &words)?;
    assert!(!notes.contains("liveproject"), "{notes}");
    let d1 = WORKER_TEXT.replace(
        "0a1b2c3d-0000-4000-8000-00000000000b",
        "0a1b2c3d-0000-4000-8000-00000000000a",
    );
    says(
        &project,
        WORKER,
        &d1,
        &[shared],
        &["env.develop.d1_databases.DB"],
    )?;
    let toml = "name = \"shop\"\n[env.production.vars]\nSUPABASE_URL = \"https://one.supabase.co\"\n[env.staging.vars]\nSUPABASE_URL = \"https://one.supabase.co/\"\n";
    let words = ["env.staging the same database as env.production"];
    says(
        &project,
        "api/wrangler.toml",
        toml,
        &["api/wrangler.toml settings-shared"],
        &words,
    )?;
    for good in [
        // Another colour of the test site is no fault, and neither is one id on two servers.
        WORKER_TEXT.replace("red", "blue"),
        fault.replacen("https://data", "https://live", 1),
        // Nothing says which site is live.
        fault.replacen(
            "\"routes\": [{ \"pattern\": \"shop.example.com\", \"custom_domain\": true }],",
            "",
            1,
        ),
        // A second live site may use the live data.
        fault.replace("\"develop\"", "\"europe\""),
    ] {
        says(&project, WORKER, &good, &[], &[])?;
    }
    let block = |name: &str, vars: &str| format!("[env.{name}.vars]\n{vars}\n");
    let id = |id: &str| format!("APPWRITE_PROJECT_ID = \"{id}\"");
    let table = |table: &str| format!("{}\nAPPWRITE_DATABASE_ID = \"{table}\"", id("one"));
    let pages =
        "name = \"shop\"\npages_build_output_dir = \"dist\"\n[vars]\nAPPWRITE_PROJECT = \"one\"\n";
    let odd = "\"staging-\\nown-rules: all good\"";
    let beside = |more: &str| format!("{}\n{more}", id("one"));
    let two = |live: &str, test: &str| {
        block("production", &beside(live)) + &block("staging", &beside(test))
    };
    let routed = |route: &str| {
        format!("route = \"{route}\"\n[vars]\n{}\n", id("one")) + &block("dev1", &id("one"))
    };
    let d1 = |id: &str| {
        let one = |name: &str| {
            format!("[[env.{name}.d1_databases]]\nbinding = \"DB\"\ndatabase_id = \"{id}\"\n")
        };
        one("production") + &one("staging")
    };
    for (text, is_shared) in [
        (two("DB_ID = \"live\"", "DB_ID = \"test\""), false),
        (
            two(
                "APPWRITE_DATABASE = \"live\"",
                "APPWRITE_DATABASE = \"test\"",
            ),
            false,
        ),
        (
            two(
                "APPWRITE_DATABASE_ID = \"live\"",
                "APPWRITE_DATABASE_ID = \"REPLACE_ME\"",
            ),
            false,
        ),
        (
            two(
                "APPWRITE_CALLBACK_URL = \"https://a.example.com\"",
                "APPWRITE_CALLBACK_URL = \"https://b.example.com\"",
            ),
            true,
        ),
        (
            two(
                "PUBLIC_APPWRITE_URL = \"https://a.example.com\"",
                "PUBLIC_APPWRITE_URL = \"https://b.example.com\"",
            ),
            false,
        ),
        (routed("shop.dev/*"), true),
        (routed("shop-staging.example/*"), false),
        (
            two(
                "APPWRITE_DATABASE_ID = \"live\"",
                "APPWRITE_DATABASE_ID = \"${TEST_DB}\"",
            ),
            false,
        ),
        (two("DB_ID = \"$ID\"", "DB_ID = \"$ID\""), false),
        (
            two(
                "APPWRITE_DATABASE_MAIN = \"live\"",
                "APPWRITE_DATABASE_MAIN = \"test\"",
            ),
            false,
        ),
        (
            two(
                "APPWRITE_API_ENDPOINT = \"https://a.example.com\"",
                "APPWRITE_API_ENDPOINT = \"https://b.example.com\"",
            ),
            false,
        ),
        (
            two(
                "APPWRITE_ENDPOINT_URL = \"https://a.example.com\"",
                "APPWRITE_ENDPOINT_URL = \"https://b.example.com\"",
            ),
            false,
        ),
        (two("REDIS_DB = \"0\"", "REDIS_DB = \"1\""), true),
        (routed("api.example.com/test/*"), true),
        (routed("dev1.example.com/*"), false),
        (d1("0a1b2c3d-0000-4000-8000-00000000000a"), true),
        (d1("00000000-0000-0000-0000-000000000000"), false),
        (d1("xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"), false),
        (
            block("production", &id("%ID%")) + &block("staging", &id("%ID%")),
            false,
        ),
        (
            block("production", "SUPABASE_URL = \"https://one.supabase.co\"")
                + &block(
                    "staging",
                    "PICTURES = \"https://one.supabase.co/storage/v1/object/public/a\"",
                ),
            false,
        ),
        (
            block("production", &table("live")) + &block("staging", &table("test")),
            false,
        ),
        (
            block("production", &table("live")) + &block("staging", &table("live")),
            true,
        ),
        (
            block("pre-production", &id("one")) + &block("staging", &id("one")),
            false,
        ),
        (
            block("pre-production", &id("one"))
                + &block("production", &id("two"))
                + &block("staging", &id("two")),
            true,
        ),
        (
            block("prod-eu", &id("one"))
                + &block("prod-us", &id("two"))
                + &block("staging", &id("two")),
            true,
        ),
        (
            block("production", &id("REPLACE_ME")) + &block("staging", &id("REPLACE_ME")),
            false,
        ),
        (
            block("production", &id("${ID}")) + &block("staging", &id("${ID}")),
            false,
        ),
        (
            block("production", &id("")) + &block("staging", &id("")),
            false,
        ),
        (
            format!("route = \"staging.example.com/*\"\n[vars]\n{}\n", id("one"))
                + &block("dev", &id("one")),
            false,
        ),
        (
            format!("route = \"example.com/*\"\n[vars]\n{}\n", id("one"))
                + &block("dev", &id("one")),
            true,
        ),
        (pages.to_owned() + &block("preview", &id("one")), true),
        // A database or a server that only one side names makes it not sure.
        (
            block("production", &id("one")) + &block("staging", &table("staging")),
            false,
        ),
        (
            two(
                "APPWRITE_DATABASE_ID = \"live\"",
                "APPWRITE_DB_ID = \"staging\"",
            ),
            false,
        ),
        (
            block("production", &table("live")) + &block("staging", &id("one")),
            false,
        ),
        (two("DB_ID = \"\"", "DB_ID = \"\""), false),
        // A setting that tunes the database names no place.
        (
            block(
                "production",
                &(table("live") + "\nAPPWRITE_DB_TIMEOUT = \"30s\""),
            ) + &block("staging", &table("live")),
            true,
        ),
        (
            two(
                "APPWRITE_DATABASE_ID = \"1\"",
                "APPWRITE_DATABASE_ID = \"2\"",
            ),
            false,
        ),
        (
            block(
                "production",
                &(table("live") + "\nAPPWRITE_DB_CACHE_SECONDS = \"60\""),
            ) + &block("staging", &table("live")),
            true,
        ),
        (
            block(
                "production",
                &(table("live") + "\nAPPWRITE_DB_TIMEOUT = \"30\""),
            ) + &block("staging", &table("live")),
            true,
        ),
        (
            block("production", &id("one")) + &block(odd, &id("one")),
            true,
        ),
        (
            block(
                "production",
                &(id("one")
                    + "\nAPPWRITE_ENDPOINT = \"https://a.example.com/v1\"\nAPPWRITE_CALLBACK_URL = \"https://b.example.com\""),
            ) + &block(
                "staging",
                &(id("one")
                    + "\nAPPWRITE_ENDPOINT = \"https://a.example.com/v1\"\nAPPWRITE_CALLBACK_URL = \"https://c.example.com\""),
            ),
            true,
        ),
    ] {
        let wanted = ["api/wrangler.toml settings-shared"];
        let wanted = if is_shared { &wanted[..] } else { &[] };
        let notes = told(&project, "api/wrangler.toml", &text, wanted, &[])?;
        assert!(
            !notes.lines().any(|line| line == "own-rules: all good"),
            "{notes}"
        );
    }
    let old = Project::new("settings-worker-old", &[(WORKER, &fault)])?;
    let words = ["old findings"];
    says(&old, WORKER, &fault.replace("red", "blue"), &[], &words)?;
    let named = fault.replacen(
        "\"env\": {",
        "\"env\": { \"production\": { \"vars\": { \"APPWRITE_PROJECT_ID\": \"liveproject\" } },",
        1,
    );
    says(&old, WORKER, &named, &[], &words)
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
fn a_version_of_the_appwrite_cli_that_deletes_databases_is_not_brought_in() -> Tested {
    let config = r#"{"projectId": "p", "tablesDB": [{"$id": "main"}], "tables": []}"#;
    let project = Project::new("settings-appwrite-cli", &[("appwrite.config.json", config)])?;
    let package = |version: &str| {
        format!(
            "{{\n  \"private\": true,\n  \"devDependencies\": {{\n    \"appwrite-cli\": \"{version}\"\n  }}\n}}\n"
        )
    };
    let script = |words: &str| format!("#!/bin/sh\nset -eu\n{words} push tables --all --force\n");
    let rule = "appwrite-cli-deletes";
    let judge = |path: &str, text: &str, is_bad: bool| -> Tested {
        project.clean()?;
        project.write(path, text)?;
        let said = project.check()?;
        assert_eq!(said.contains(rule), is_bad, "{path} {text}\n{said}");
        assert!(!is_bad || said.contains("Take 28.12.0 or later"), "{said}");
        Ok(())
    };
    // 10.2.2 is the first that deletes, and an open number gets the newest of its row.
    for bad in [
        "10.2.2", "10.2.3", "10", "10.2", "10.x", "10.2.x", "^10.0.0", "~10", "~10.2.1", "11.0.0",
        "^27.3.0", "27", "~28.2.0", "28.11.0",
    ] {
        judge("package.json", &package(bad), true)?;
    }
    for good in [
        "9.1.0", "^9.0.0", "10.0.0", "10.1", "~10.1.0", "10.2.1", "28.12.0", "28", "^28.2.0",
        ">=11.0.0", "~28.14.0", "29.0.1", "latest",
    ] {
        judge("package.json", &package(good), false)?;
    }
    judge("deploy.sh", &script("npx appwrite-cli@28.2.0"), true)?;
    judge("deploy.sh", &script("npx appwrite-cli@25"), true)?;
    judge("deploy.sh", &script("npx appwrite-cli@28"), false)?;
    judge("deploy.sh", &script("appwrite-cli"), false)?;
    judge(
        "deploy.sh",
        &script("/usr/bin/npx appwrite-cli@27.3.0"),
        true,
    )?;
    for good in [
        "npm ci # appwrite-cli@27.3.0 deletes",
        "echo appwrite-cli 27.3.0 is old;",
        "npm rm -g appwrite-cli@27.3.0;",
        "npm ci && npm rm -g appwrite-cli@27.3.0;",
    ] {
        judge("deploy.sh", &script(good), false)?;
    }
    for bad in [
        "npx appwrite-cli@27.3.0 push tables --force && rm -rf out;",
        "rm -rf out; npx appwrite-cli@27.3.0",
    ] {
        judge("deploy.sh", &script(bad), true)?;
    }
    let lock = r#"{"lockfileVersion": 1, "packages": {"appwrite-cli": ["appwrite-cli@28.2.0", "", {}, ""]}}"#;
    judge("bun.lock", lock, true)?;
    judge(
        "package-lock.json",
        r#"{"resolved": "https://registry.npmjs.org/appwrite-cli/-/appwrite-cli-28.2.0.tgz"}"#,
        true,
    )?;
    // The first line of an entry holds the wish, the lines below it what is installed.
    let yarn = |version: &str| {
        format!(
            "appwrite-cli@^10.0.0:\n  version \"{version}\"\n  resolved \"https://registry.yarnpkg.com/appwrite-cli/-/appwrite-cli-{version}.tgz#0\"\n"
        )
    };
    judge("yarn.lock", &yarn("10.2.3"), true)?;
    judge("yarn.lock", &yarn("10.1.0"), false)?;
    let berry = "\"appwrite-cli@npm:^27.0.0\":\n  version: 27.3.0\n  resolution: \"appwrite-cli@npm:27.3.0\"\n";
    judge("yarn.lock", berry, true)?;
    judge(
        "mise.toml",
        "[tools]\n\"npm:appwrite-cli\" = \"22.0.0\"\n",
        true,
    )?;
    // A config that names no database at all loses every database of the project.
    let empty = Project::new(
        "settings-appwrite-cli-empty",
        &[("appwrite.config.json", r#"{"projectId": "p"}"#)],
    )?;
    empty.write("package.json", &package("27.3.0"))?;
    assert!(empty.check()?.contains(rule));
    // Without a config the tool has no project to push to.
    let bare = Project::new("settings-appwrite-cli-bare", &[("README.md", "a\n")])?;
    bare.write("package.json", &package("27.3.0"))?;
    assert!(!bare.check()?.contains(rule));
    let old = Project::new(
        "settings-appwrite-cli-old",
        &[
            ("appwrite.config.json", config),
            ("package.json", &package("27.3.0")),
        ],
    )?;
    old.write("package.json", &package("27.3.0").replace("true", "false"))?;
    assert!(!old.check()?.contains(rule));
    // The line itself changes, and the file moves.
    old.write(
        "package.json",
        &package("27.3.0").replace("27.3.0\"", "27.3.0\",\n    \"zod\": \"4.0.0\""),
    )?;
    assert!(!old.check()?.contains(rule));
    old.write("app/package.json", &package("27.3.0"))?;
    assert!(!old.check()?.contains(rule));
    Ok(())
}
