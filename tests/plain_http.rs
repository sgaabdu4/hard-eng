mod scratch;
mod ws;

use hard_eng::record::Outcome;
use std::error::Error;
use std::fs;
use ws::{Repo, git, ready, text};

type Fine = Result<(), Box<dyn Error>>;

const RULE: &str = "plain-http-address";

fn put(repo: &Repo, path: &str, body: &str) -> Fine {
    let file = repo.root.join(path);
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, body)?;
    Ok(())
}

fn check(repo: &Repo) -> Result<String, Box<dyn Error>> {
    if repo.records.exists() {
        fs::remove_dir_all(&repo.records)?;
    }
    let out = repo.run("check")?;
    Ok(text(&out.stdout) + &text(&out.stderr))
}

fn outcome(repo: &Repo) -> Result<Option<Outcome>, Box<dyn Error>> {
    let mut records = repo.records(&["own-rules"])?;
    Ok(records.remove("own-rules").map(|record| record.result))
}

fn places(said: &str) -> Vec<&str> {
    let lines = said.lines().filter(|line| line.contains(RULE));
    let mut places: Vec<&str> = lines
        .filter_map(|line| line.split_once(RULE))
        .map(|(place, _)| place.trim_end_matches([':', ' ']))
        .collect();
    places.sort_unstable();
    places
}

#[test]
fn a_hosted_address_in_an_environment_file_is_https() -> Fine {
    let mut repo = ready("http-planted")?;
    // The base holds each file, so what else its settings lack is old and only an address is new.
    for (path, body) in [
        (
            "environments/production.json",
            "{\n  \"api\": \"\",\n  \"safe\": \"\",\n  \"escaped\": \"\"\n}\n",
        ),
        ("environments/staging.json", "{ \"api\": \"\" }\n"),
        ("environments/local.json", "{ \"api\": \"\" }\n"),
        ("apps/web/.env.production", "SENTRY_DSN=\n"),
        (".env.development", "A=\n"),
        (".env.local", "A=\n"),
    ] {
        put(&repo, path, body)?;
    }
    git(&repo.root, &["add", "-A", "-f"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    put(
        &repo,
        "environments/production.json",
        "{\n  \"api\": \"http://api.acme-shop.dev/v1\",\n  \"safe\": \"https://api.acme-shop.dev\",\n  \"escaped\": \"http:\\/\\/cdn.acme-shop.dev\"\n}\n",
    )?;
    put(
        &repo,
        "environments/staging.json",
        "{ \"api\": \"HTTP://93.184.216.34:8080\" }\n",
    )?;
    put(
        &repo,
        "apps/web/.env.production",
        "SENTRY_DSN=http://0123456789abcdef@o1.ingest.sentry.io/2\n",
    )?;
    put(&repo, ".env.example", "API_URL=http://shop.acme.io\n")?;
    let good = [
        "A=http://localhost:3000",
        "B=http://127.0.0.1:5432/x",
        "C=http://[::1]:80",
        "D=http://10.1.2.3",
        "E=http://172.20.0.4",
        "F=http://192.168.1.10",
        "G=http://169.254.169.254/latest",
        "H=http://supabase_kong:8000",
        "I=http://printer.local",
        "J=http://api.shop.test",
        "K=http://web.localhost:3000",
        "L=http://host.docker.internal",
        "M=http://api.example.com",
        "N=http://www.w3.org/2000/svg",
        "Q=http://json-schema.org/draft-07/schema#",
        "R=http://x.default.svc:80",
        "S=http://hl7.org/fhir/StructureDefinition/Patient",
        "T=http://api.$NAMESPACE.svc:8080",
        "# see http://api.acme-shop.dev",
        "O=\"http://localhost:${PORT}\"",
        "P=https://api.acme-shop.dev # not http://api.acme-shop.dev",
        "",
    ]
    .join("\n");
    put(&repo, ".env.development", &good)?;
    put(&repo, ".env.local", "A=http://api.acme-shop.dev\n")?;
    put(
        &repo,
        "environments/local.json",
        "{ \"api\": \"http://api.acme-shop.dev\" }\n",
    )?;
    put(
        &repo,
        "docs/notes.json",
        "{ \"api\": \"http://api.acme-shop.dev\" }\n",
    )?;
    let said = check(&repo)?;
    assert_eq!(
        places(&said),
        [
            ".env.example:1",
            "apps/web/.env.production:1",
            "environments/production.json:2",
            "environments/production.json:4",
            "environments/staging.json:1",
        ],
        "{said}"
    );
    assert!(said.contains("o1.ingest.sentry.io"), "{said}");
    assert!(!said.contains("0123456789abcdef"), "{said}");
    assert_eq!(outcome(&repo)?, Some(Outcome::Failure), "{said}");

    for path in [
        "environments/production.json",
        "environments/staging.json",
        "apps/web/.env.production",
        ".env.example",
    ] {
        repo.edit(path, |text| {
            let text = text.replace("http:\\/\\/", "https://");
            text.replace("http://", "https://")
                .replace("HTTP://", "https://")
        })?;
    }
    let said = check(&repo)?;
    assert_eq!(places(&said), Vec::<&str>::new(), "{said}");
    assert_eq!(outcome(&repo)?, Some(Outcome::Success), "{said}");
    Ok(())
}

#[test]
fn an_old_address_is_counted_and_a_part_that_only_a_run_knows_is_named() -> Fine {
    let mut repo = ready("http-old")?;
    put(&repo, ".env.production", "A=http://api.acme-shop.dev\n")?;
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "base"])?;
    repo.base = git(&repo.root, &["rev-parse", "HEAD"])?;
    repo.append(".env.production", "B=http://${API_HOST}/v1\n")?;
    let said = check(&repo)?;
    assert_eq!(places(&said), Vec::<&str>::new(), "{said}");
    assert!(said.contains("own-rules: 1 old finding"), "{said}");
    assert!(
        said.contains("own-rules: .env.production:2 has an http address whose host is not known"),
        "{said}"
    );
    repo.append(".env.production", "C=http://api.$REGION.acme-shop.dev\n")?;
    let said = check(&repo)?;
    assert_eq!(places(&said), [".env.production:3"], "{said}");
    assert!(said.contains("http://api.$REGION.acme-shop.dev"), "{said}");
    Ok(())
}

#[test]
fn the_shared_address_range_is_near_and_no_address_beside_it() -> Fine {
    let repo = ready("http-shared-range")?;
    let text = [
        "A=http://100.64.0.1",
        "B=http://100.127.255.254",
        "C=http://100.63.255.254",
        "D=http://100.128.0.1",
        "",
    ]
    .join("\n");
    put(&repo, ".env.production", &text)?;
    let said = check(&repo)?;
    assert_eq!(
        places(&said),
        [".env.production:3", ".env.production:4"],
        "{said}"
    );
    Ok(())
}
