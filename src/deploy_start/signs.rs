//! If a command, an action or a name shows that a job brings something to a place. A word alone shows nothing, because tests and builds use the same ones.

use crate::guard;

/// What a script, a make target or a job is called when it deploys.
const WHOLE: [&str; 5] = ["promote", "publish", "release", "rollout", "ship"];
/// With one of these before it, the name is about a deploy and is none.
const ABOUT: [&str; 14] = [
    "after", "before", "build", "check", "e2e", "lint", "notify", "plan", "smoke", "test", "tests",
    "validate", "verify", "wait",
];
/// The same for the word after it.
const PARTS: [&str; 11] = [
    "check", "config", "docs", "dry", "lint", "log", "logs", "notes", "plan", "settings", "status",
];
/// Programs that start the script or the target that they name.
const STARTERS: [&str; 19] = [
    "bash", "bun", "bunx", "dart", "dash", "deno", "just", "make", "node", "npm", "npx", "pnpm",
    "pnpx", "python", "python3", "sh", "task", "tsx", "yarn",
];
/// Words between such a program and the name.
const STEPS: [&str; 5] = ["run", "run-script", "exec", "dlx", "x"];
/// Programs that copy files to another machine.
const COPIES: [&str; 4] = ["lftp", "rsync", "scp", "sftp"];
/// Programs with the words that make them deploy.
const PAIRS: [(&str, &[&str]); 40] = [
    ("amplify", &["publish", "push"]),
    ("appwrite", &["deploy", "push"]),
    (
        "aws",
        &[
            "deploy",
            "sync",
            "cp",
            "update-function-code",
            "update-service",
        ],
    ),
    ("az", &["deploy", "up"]),
    ("bun", &["publish"]),
    ("cargo", &["publish"]),
    ("cdk", &["deploy"]),
    ("convex", &["deploy"]),
    ("copilot", &["deploy"]),
    ("dart", &["publish"]),
    ("docker", &["push", "deploy"]),
    ("dotnet", &["push"]),
    ("eas", &["submit", "update"]),
    ("eb", &["deploy"]),
    ("firebase", &["deploy"]),
    ("fly", &["deploy"]),
    ("flyctl", &["deploy"]),
    ("gcloud", &["deploy"]),
    ("gem", &["push"]),
    ("gsutil", &["cp", "rsync"]),
    ("helm", &["install", "upgrade"]),
    ("helmfile", &["apply", "sync"]),
    ("kamal", &["deploy", "redeploy"]),
    (
        "kubectl",
        &[
            "apply", "create", "patch", "replace", "restart", "scale", "set",
        ],
    ),
    ("netlify", &["deploy"]),
    ("npm", &["publish"]),
    ("pnpm", &["publish", "deploy"]),
    ("podman", &["push"]),
    ("pulumi", &["up"]),
    ("railway", &["up"]),
    ("sam", &["deploy"]),
    ("serverless", &["deploy"]),
    ("sst", &["deploy"]),
    ("supabase", &["deploy", "push"]),
    ("terraform", &["apply"]),
    ("tofu", &["apply"]),
    ("twine", &["upload"]),
    ("vercel", &["deploy"]),
    ("wrangler", &["deploy", "publish"]),
    ("yarn", &["publish"]),
];

/// The name of a job, a stage, a step, a script or a target.
pub(super) fn is_name(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if let [word] = &words[..]
        && WHOLE.contains(&word.as_str())
    {
        return true;
    }
    let is_deploy = |word: &String| ["deploy", "deploys", "redeploy"].contains(&word.as_str());
    let Some(at) = words.iter().position(is_deploy) else {
        return false;
    };
    let (before, after) = (words.iter().take(at), words.get(at + 1));
    !before
        .into_iter()
        .any(|word| ABOUT.contains(&word.as_str()))
        && !after.is_some_and(|word| PARTS.contains(&word.as_str()))
}

/// An action by its name, such as `actions/deploy-pages@v4`.
pub(super) fn is_action(uses: &str) -> bool {
    is_name(uses.split('@').next().unwrap_or(uses))
}

pub(super) fn is_script(text: &str) -> bool {
    guard::programs(&plain(text))
        .iter()
        .any(|words| is_command(words))
}

/// The text with a word in the place of each expression of the host.
fn plain(text: &str) -> String {
    let mut parts = text.split("${{");
    let mut all = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        all.push('x');
        all.push_str(part.split_once("}}").map_or("", |(_, rest)| rest));
    }
    all
}

fn is_command(words: &[String]) -> bool {
    let Some((first, rest)) = words.split_first() else {
        return false;
    };
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let program = name(first);
    // Such a run changes nothing in the shared place.
    if rest
        .iter()
        .any(|word| ["--dry-run", "--dryrun", "--local", "--help"].contains(&&**word))
    {
        return false;
    }
    if COPIES.contains(&&*program) {
        return true;
    }
    let operands: Vec<&String> = rest.iter().filter(|word| !word.starts_with('-')).collect();
    let pair = PAIRS.iter().find(|(own, _)| *own == program);
    if pair.is_some_and(|(_, all)| operands.iter().any(|word| all.contains(&&***word))) {
        // `npm run publish` and `npm test push` name a script.
        let is_script = STARTERS.contains(&&*program) && !is_first(&operands, pair);
        if !is_script {
            return true;
        }
    }
    if !STARTERS.contains(&&*program) {
        return is_file(first) && is_script_name(&name(first));
    }
    let mut named = rest.iter();
    let at = named.position(|word| !word.starts_with('-') && !STEPS.contains(&&**word));
    let Some(started) = at.and_then(|at| rest.get(at..)) else {
        return false;
    };
    let is_other = started
        .first()
        .is_some_and(|word| PAIRS.iter().any(|(own, _)| own == word) && *word != program);
    is_other && is_command(started)
        || started
            .first()
            .is_some_and(|word| is_script_name(&name(word)))
}

fn is_first(operands: &[&String], pair: Option<&(&str, &[&str])>) -> bool {
    let words = operands.iter().find(|word| **word != "pub");
    words.is_some_and(|word| pair.is_some_and(|(_, all)| all.contains(&&***word)))
}

fn is_file(path: &str) -> bool {
    path.contains('/') || path.contains('.') || is_name(path)
}

/// The file of a test about a deploy is none.
fn is_script_name(file: &str) -> bool {
    let stem = match file.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => file,
    };
    ![".test", ".spec", "_test"]
        .iter()
        .any(|end| stem.ends_with(end))
        && is_name(stem)
}

#[test]
fn a_deploy_is_told_from_the_usual_words_of_a_test() {
    for text in [
        "./deploy.sh",
        "cd app && bash scripts/deploy.sh ${{ inputs.place }}",
        "npm run deploy:staging",
        "make deploy",
        "npx firebase deploy --only hosting",
        "bunx wrangler pages deploy dist",
        "supabase db push",
        "kubectl apply -f k8s",
        "helm upgrade --install app chart",
        "terraform apply -auto-approve",
        "docker push registry/app",
        "rsync -a out/ host:/srv",
        "npm publish",
        "dart pub publish --force",
        "gcloud run deploy app",
        "aws s3 cp dist s3://site --recursive --acl public-read",
        "aws s3 sync s3://staging s3://live",
        "aws s3 sync dist $BUCKET",
        "gsutil -m rsync -r dist gs://site",
        "scp -i key app.tar host:/srv",
        "rsync -a out/ ${{ secrets.HOST }}",
    ] {
        assert!(is_script(text), "{text}");
    }
    for text in [
        "npm test",
        "uv sync --frozen\nuv run pytest",
        "cargo test --release",
        "flutter build apk --release",
        "helm lint chart",
        "dotnet publish -o out\ndotnet test",
        "npx prisma db push",
        "terraform plan",
        "echo deploy",
        "shellcheck deploy.sh",
        "bun test deploy",
        "node deploy.test.ts",
        "npm publish --dry-run",
        "supabase db push --local",
        "kubectl get pods",
        "aws s3 cp s3://fixtures/seed.json seed.json",
        "aws s3 cp --recursive s3://fixtures/a . --quiet",
        "aws s3 cp $BUCKET/seed.json ./seed.json",
        "gsutil cp gs://fixtures/seed.json .",
        "scp -i key host:/srv/file .",
        "rsync -a host:/srv/ ./srv --delete",
        "supabase db push --db-url postgresql://postgres:postgres@localhost:5432/postgres",
        "docker push localhost:5000/app",
        "docker push 127.0.0.1:5000/app",
    ] {
        assert!(!is_script(text), "{text}");
    }
    for text in ["Deploy to test", "deploy", "api-deploy", "ship", "Redeploy"] {
        assert!(is_name(text), "{text}");
    }
    for text in [
        "Check the deployment settings",
        "smoke after deploy",
        "test-deploy",
        "release notes",
        "Get deploy URL",
        "Read the deploy URL",
        "Download the deploy artifact",
        "Await deploy",
        "Comment deploy link",
        "Deploy URL",
    ] {
        assert!(!is_name(text), "{text}");
    }
    assert!(is_action("actions/deploy-pages@v4") && is_action("azure/webapps-deploy@v3"));
    assert!(!is_action("azure/setup-helm@v4") && !is_action("actions/checkout@deploy"));
}
