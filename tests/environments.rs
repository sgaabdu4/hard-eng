mod command;
mod scratch;

use scratch::scratch;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Tested = Result<(), Box<dyn Error>>;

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

struct Project {
    root: PathBuf,
    records: PathBuf,
    base: String,
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!("git {args:?}: {}", out.stderr.escape_ascii()).into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

impl Project {
    /// The files are on the base branch.
    fn new(name: &str, files: &[(&str, &str)]) -> Result<Project, Box<dyn Error>> {
        let top = scratch(name)?;
        let mut project = Project {
            root: top.join("repo"),
            records: top.join("records"),
            base: String::new(),
        };
        fs::create_dir_all(&project.root)?;
        git(&project.root, &["init", "-q"])?;
        project.write("README.md", "A project.\n")?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        project.commit()?;
        Ok(project)
    }

    fn commit(&mut self) -> Tested {
        git(&self.root, &["add", "-A"])?;
        git(&self.root, &["commit", "-q", "-m", "base"])?;
        self.base = git(&self.root, &["rev-parse", "HEAD"])?;
        Ok(())
    }

    /// Back to the base.
    fn clean(&self) -> Tested {
        git(&self.root, &["reset", "-q", "--hard", &self.base])?;
        git(&self.root, &["clean", "-qfd"])?;
        Ok(())
    }

    fn write(&self, path: &str, text: &str) -> Tested {
        let file = self.root.join(path);
        fs::create_dir_all(file.parent().ok_or("no folder")?)?;
        fs::write(file, text)?;
        Ok(())
    }

    fn check(&self) -> Result<String, Box<dyn Error>> {
        if self.records.exists() {
            fs::remove_dir_all(&self.records)?;
        }
        let out = command::program()?
            .args(["check", "--base", &self.base, "--records"])
            .arg(&self.records)
            .current_dir(&self.root)
            .output()?;
        let mut said = String::from_utf8(out.stdout)?;
        said.push_str(&String::from_utf8(out.stderr)?);
        assert!(self.records.exists(), "check judged nothing:\n{said}");
        Ok(said)
    }

    /// The findings of these rules as `file rule`, and the lines of the job.
    fn found(&self) -> Result<(Vec<String>, String), Box<dyn Error>> {
        let said = self.check()?;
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
    fn says(&self, path: &str, text: &str, wanted: &[&str], words: &[&str]) -> Tested {
        self.clean()?;
        self.write(path, text)?;
        let (found, notes) = self.found()?;
        assert_eq!(found, wanted, "{path} {text}\n{notes}");
        for word in words {
            assert!(notes.contains(word), "{path} {text}\n{word}\n{notes}");
        }
        Ok(())
    }
}

#[test]
fn a_setting_that_was_forgotten_for_live_stops_the_change() -> Tested {
    let project = Project::new("settings-missing", &GOOD)?;
    let more = STAGING_TEXT.replace(
        r#""zoom": 3"#,
        r#""zoom": 3, "tiles": {"kind": "hidden-word-1", "size": 9}"#,
    );
    project.says(
        STAGING,
        &more,
        &[
            "environments/local.json settings-missing",
            "environments/production.json settings-missing",
        ],
        &["own-rules: environments/production.json: lacks a setting that another environment has: map.tiles.kind, map.tiles.size"],
    )?;
    assert!(!project.found()?.1.contains("hidden-word-1"));
    project.says(STAGING, &format!("{STAGING_TEXT}\n"), &[], &[])?;
    let odd = STAGING_TEXT.replace(r#""zoom": 3"#, r#""zoom": "3""#);
    project.says(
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
        project.found()?
    };
    assert!(kept.is_empty(), "{kept:?}\n{notes}");
    assert!(notes.contains("old finding"), "{notes}");
    let more = STAGING_TEXT.replace(r#""zoom": 3"#, r#""zoom": 3, "tiles": true"#);
    project.says(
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
    project.says(
        LIVE,
        &empty,
        &[tracker],
        &["`environment` set to \"production\" beside it: sentry.dsn"],
    )?;
    let named = LIVE_TEXT.replace(r#""environment": "production""#, r#""environment": "live""#);
    project.says(LIVE, &named, &[tracker], &["sentry.dsn"])?;
    let slash = LIVE_TEXT.replace("sentry.io/12", "sentry.io/12/");
    project.says(
        LIVE,
        &slash,
        &[tracker],
        &["no slash at the end: sentry.dsn"],
    )?;
    let sends = LOCAL_TEXT.replace("null", r#""https://abc@o1.ingest.sentry.io/9""#);
    let local = "environments/local.json error-tracker";
    project.says(LOCAL, &sends, &[local], &["sends no errors: sentry.dsn"])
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
    project.says(DEPLOY, DEPLOYS, &all, &words)?;
    let named = DEPLOYS.replace(
        "environment: production",
        "environment:\n      name: ${{ github.ref == 'refs/heads/production' && 'staging' || 'preview' }}",
    );
    let (found, notes) = {
        project.clean()?;
        project.write(DEPLOY, &named)?;
        project.found()?
    };
    assert!(notes.contains("deploys to staging"), "{notes}");
    assert!(
        !notes.contains("deploys to production"),
        "{found:?}\n{notes}"
    );
    let notary = DEPLOYS
        .replace("    environment: production\n", "")
        .replace("./deploy.sh", "xcrun notarytool submit a.dmg --wait");
    project.says(DEPLOY, &notary, &all, &words)?;
    project.says(
        DEPLOY,
        &DEPLOYS.replace("environment: production", "environment: preview"),
        &[],
        &[],
    )?;
    project.says(
        "wrangler.toml",
        "name = \"a\"\n",
        &[
            "environments/local.json settings-file",
            "environments/production.json settings-file",
            "wrangler.toml error-tracker",
        ],
        &[],
    )?;
    project.says("tests/app/wrangler.toml", "name = \"a\"\n", &[], &[])?;
    project.says("appwrite.config.json", "{\"projectId\": \"a\"}\n", &[], &[])?;
    let gitlab = "stages: [ship]\nship:\n  stage: ship\n  environment: {name: production}\n  script: [./deploy.sh]\n";
    project.clean()?;
    project.write(".gitlab-ci.yml", gitlab)?;
    let (_, notes) = project.found()?;
    assert!(
        notes.contains(".gitlab-ci.yml: the job `ship` deploys to production"),
        "{notes}"
    );
    Ok(())
}

#[test]
fn a_deploy_that_the_base_has_stops_no_change() -> Tested {
    let project = Project::new("settings-deploy-old", &[(DEPLOY, DEPLOYS)])?;
    project.says(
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
    project.says(
        LIVE,
        &url,
        &[shared],
        &["production.json: has one value with environments/staging.json: apiUrl"],
    )?;
    assert!(!project.found()?.1.contains("staging.example.com"));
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
        let (found, notes) = project.found()?;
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
        let (found, notes) = project.found()?;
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
        project.says(path, text, &[&one(path)], &[words])?;
    }
    for path in [
        "environments/schema.json",
        "environments/a.schema.json",
        ".env.example",
    ] {
        project.says(path, "{}\n", &[], &[])?;
    }
    project.clean()?;
    fs::remove_file(project.root.join(LIVE))?;
    let (found, notes) = project.found()?;
    assert_eq!(found, [one(LIVE)], "{notes}");
    assert!(notes.contains("`environments` of hard-eng.json"), "{notes}");
    project.write(
        "hard-eng.json",
        "{\"schema_version\": 1, \"environments\": [\"local\", \"staging\"]}\n",
    )?;
    let (found, notes) = project.found()?;
    assert!(found.is_empty(), "{notes}");
    project.write(LIVE, LIVE_TEXT)?;
    let (found, notes) = project.found()?;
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
    project.says("environments/live/main.tf", "a = 2\n", &[], &[])?;
    project.says(".env.staging", "A=1\n", &[], &[])
}
