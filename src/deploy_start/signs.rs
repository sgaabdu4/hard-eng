//! If a command, an action or a name shows that a job brings something to a place. A word alone shows nothing, because tests and builds use the same ones.

use crate::guard;

/// What a script, a make target or a job is called when it deploys.
const WHOLE: [&str; 5] = ["promote", "publish", "release", "rollout", "ship"];
/// With one of these before it, the name is about a deploy and is none.
const ABOUT: [&str; 22] = [
    "after", "await", "before", "build", "check", "comment", "download", "e2e", "fetch", "find",
    "get", "lint", "notify", "plan", "print", "read", "smoke", "test", "tests", "validate",
    "verify", "wait",
];
/// The same for the word after it.
const PARTS: [&str; 16] = [
    "check", "config", "docs", "dry", "link", "links", "lint", "log", "logs", "notes", "plan",
    "settings", "status", "summary", "url", "urls",
];
/// Programs that start the script or the target that they name.
const STARTERS: [&str; 19] = [
    "bash", "bun", "bunx", "dart", "dash", "deno", "just", "make", "node", "npm", "npx", "pnpm",
    "pnpx", "python", "python3", "sh", "task", "tsx", "yarn",
];
/// Words between such a program and the name.
const STEPS: [&str; 5] = ["run", "run-script", "exec", "dlx", "x"];
/// With one of these the run changes nothing in the shared place.
const LOCAL: [&str; 4] = ["--dry-run", "--dryrun", "--local", "--help"];
const HERE: [&str; 2] = ["localhost", "127.0.0.1"];
/// Options that name the address of the place.
const TO: [&str; 7] = [
    "--api-server",
    "--db-url",
    "--endpoint-url",
    "--host",
    "--registry",
    "--server",
    "--url",
];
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

/// Words of a script that choose what it runs, so its commands are not sure to run.
const CHOICES: [&str; 5] = ["[", "[[", "case", "if", "test"];
/// Options whose value names the place of a deploy.
const PLACES: [&str; 14] = [
    "--context",
    "--env",
    "--environment",
    "--mode",
    "--namespace",
    "--profile",
    "--project",
    "--stack",
    "--stage",
    "--target",
    "-P",
    "-e",
    "-n",
    "-s",
];
/// The commands of Vercel that put nothing into production.
const NO_VERCEL_DEPLOY: [&str; 13] = [
    "alias", "build", "domains", "env", "git", "inspect", "link", "list", "logs", "ls", "pull",
    "teams", "whoami",
];

/// How sure the words of a command are about production.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Live {
    /// `--prod` is the main place of a project, which can be one for tests.
    Flag,
    Named,
}

/// If a script sends something to a place that it calls production, and if it always does.
pub(super) fn to_production(text: &str) -> Option<(Live, bool)> {
    let programs = guard::programs(&plain(text));
    let live = programs
        .iter()
        .filter_map(|words| command_to(words))
        .max()?;
    let is_choice = |word: &str| CHOICES.contains(&word);
    let has_choice = text.contains("${{") || text.split_whitespace().any(is_choice);
    Some((live, !has_choice))
}

/// The same for the inputs of an action that starts one of the programs, such as `cloudflare/wrangler-action`.
pub(super) fn action_to_production(uses: &str, inputs: &[&str]) -> Option<(Live, bool)> {
    let name = uses.split('@').next()?.rsplit('/').next()?;
    let mut words = name.split(|c: char| !c.is_alphanumeric());
    let (program, _) = words.find_map(|word| PAIRS.iter().find(|(own, _)| *own == word))?;
    let texts = inputs.iter().map(|text| format!("{program} {text}"));
    texts.filter_map(|text| to_production(&text)).max()
}

fn command_to(words: &[String]) -> Option<Live> {
    let bare = |word: &String| {
        let name = word.rsplit('/').next().unwrap_or(word);
        name.split('@').next().unwrap_or(name).to_owned()
    };
    // `npx vercel@latest` starts the program that it names.
    let is_program = |word: &&String| PAIRS.iter().any(|(own, _)| *own == bare(word));
    let first = words.first()?;
    let step = |word: &&String| word.starts_with('-') || STEPS.contains(&word.as_str());
    let at = if STARTERS.contains(&&*bare(first)) {
        1 + words.iter().skip(1).take_while(step).count()
    } else {
        0
    };
    let mut own = words.to_vec();
    if at > 0 && words.get(at).as_ref().is_some_and(is_program) {
        own.drain(..at);
    }
    if let Some(word) = own.first_mut().filter(|word| is_program(&&**word)) {
        *word = bare(word);
    }
    let rest = own.get(1..)?;
    let is_vercel = own.first().is_some_and(|word| word == "vercel")
        && !rest.iter().any(|word| {
            NO_VERCEL_DEPLOY.contains(&word.as_str()) || LOCAL.contains(&word.as_str())
        });
    if !is_vercel && !is_command(&own) {
        return None;
    }
    let is_live = |text: &str| {
        let mut parts = text.split(|c: char| !c.is_alphanumeric());
        parts.any(|part| ["prd", "prod", "production"].contains(&part))
            && super::names_production(text).yes
    };
    let before = std::iter::once("").chain(rest.iter().map(String::as_str));
    let is_named = rest
        .iter()
        .zip(before)
        .any(|(word, before)| match word.split_once('=') {
            Some((option, value)) => PLACES.contains(&option) && is_live(value),
            None => word == "--production" || PLACES.contains(&before) && is_live(word),
        });
    // `npm run deploy:production` and `./deploy-prod.sh` name the place themselves.
    let script = own.get(if at > 0 && at < own.len() { at } else { 0 });
    if is_named || script.is_some_and(|word| is_live(&bare(word))) {
        return Some(Live::Named);
    }
    rest.iter()
        .any(|word| word == "--prod")
        .then_some(Live::Flag)
}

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

/// The workflows that a script starts through the host, by file or by name.
pub(super) fn started_workflows(text: &str) -> Vec<String> {
    let of_address = |word: &String| {
        let (before, _) = word.split_once("/dispatches")?;
        let (path, name) = before.rsplit_once('/')?;
        path.ends_with("workflows").then(|| name.to_owned())
    };
    let mut found = Vec::new();
    for words in guard::programs(&plain(text)) {
        let program = words.first().map(|word| word.rsplit('/').next());
        if program == Some(Some("gh"))
            && let Some(at) = words
                .windows(2)
                .position(|two| two == ["workflow", "run"].map(str::to_owned))
        {
            let rest = words.get(at + 2..).unwrap_or_default();
            found.extend(rest.iter().filter(|word| !word.starts_with('-')).cloned());
        }
        if [Some(Some("gh")), Some(Some("curl"))].contains(&program) {
            found.extend(words.iter().filter_map(of_address));
        }
    }
    found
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
    if rest.iter().any(|word| LOCAL.contains(&&**word)) {
        return false;
    }
    if COPIES.contains(&&*program) {
        return !goes_here(rest)
            && !is_download(rest, |word| {
                word.contains(':') && !word.contains("://") && !word.starts_with(['/', '.'])
            });
    }
    let operands: Vec<&String> = rest.iter().filter(|word| !word.starts_with('-')).collect();
    let pair = PAIRS.iter().find(|(own, _)| *own == program);
    if pair.is_some_and(|(_, all)| operands.iter().any(|word| all.contains(&&***word))) {
        // `npm run publish` and `npm test push` name a script.
        let is_script = STARTERS.contains(&&*program) && !is_first(&operands, pair);
        let is_copy = |word: &&String| ["cp", "sync", "rsync"].contains(&&***word);
        let is_copied = ["aws", "gsutil"].contains(&&*program) && operands.iter().any(is_copy);
        if is_copied {
            return !goes_here(rest)
                && !is_download(rest, |word| {
                    word.starts_with("s3://") || word.starts_with("gs://")
                });
        }
        if !is_script {
            return !goes_here(rest);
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

/// If an operand or an option for the address names this machine.
fn goes_here(words: &[String]) -> bool {
    let is_here = |place: &str| {
        let host = place.split_once("://").map_or(place, |(_, rest)| rest);
        let host = host.split('/').next().unwrap_or_default();
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        HERE.contains(&host.split(':').next().unwrap_or_default())
    };
    let before = std::iter::once("").chain(words.iter().map(String::as_str));
    words.iter().zip(before).any(|(word, before)| {
        let (option, place) = match word.split_once('=') {
            Some((option, place)) if word.starts_with('-') => (option, place),
            _ => (before, word.as_str()),
        };
        (!option.starts_with('-') || TO.contains(&option)) && is_here(place)
    })
}

/// If a copy goes from the one remote place to this machine, so the word after that place is no option.
fn is_download(words: &[String], is_remote: impl Fn(&str) -> bool) -> bool {
    let places = |is_place: &dyn Fn(&str) -> bool| -> Vec<usize> {
        let all = words.iter().enumerate();
        all.filter(|(_, word)| is_place(word))
            .map(|(at, _)| at)
            .collect()
    };
    let mut found = places(&is_remote);
    if found.is_empty() {
        found = places(&|word| {
            !word.starts_with('-') && (word == "x" || word.contains(guard::RUN_TIME))
        });
    }
    let [at] = found[..] else {
        return false;
    };
    words.get(at + 1).is_some_and(|next| {
        !next.starts_with('-') && next != "x" && !next.contains(guard::RUN_TIME)
    })
}

fn is_first(operands: &[&String], pair: Option<&(&str, &[&str])>) -> bool {
    let words = operands.iter().find(|word| **word != "pub");
    words.is_some_and(|word| pair.is_some_and(|(_, all)| all.contains(&&***word)))
}

fn is_file(path: &str) -> bool {
    path.contains('/') || path.contains('.') || is_name(path)
}

/// The file of a test about a deploy is none.
pub(super) fn is_script_name(file: &str) -> bool {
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
fn a_deploy_to_production_is_told_from_one_to_another_place() {
    for (text, wanted) in [
        ("npx vercel deploy --prod", Some((Live::Flag, true))),
        (
            "vercel --prod --yes --token $TOKEN",
            Some((Live::Flag, true)),
        ),
        (
            "bunx vercel@latest --prebuilt --prod",
            Some((Live::Flag, true)),
        ),
        (
            "vercel deploy --target=production",
            Some((Live::Named, true)),
        ),
        (
            "cd app && netlify deploy --prod --dir out",
            Some((Live::Flag, true)),
        ),
        (
            "npx wrangler deploy --env production",
            Some((Live::Named, true)),
        ),
        (
            "firebase deploy --project shop-prod",
            Some((Live::Named, true)),
        ),
        ("npm run deploy:production", Some((Live::Named, true))),
        ("bash scripts/deploy-prod.sh", Some((Live::Named, true))),
        (
            "if [ \"$GITHUB_REF\" = refs/heads/main ]; then\n  vercel --prod\nfi",
            Some((Live::Flag, false)),
        ),
        ("vercel pull --yes --environment=production", None),
        ("vercel build --prod", None),
        ("vercel deploy --prebuilt", None),
        ("netlify deploy --alias pr-1", None),
        ("wrangler deploy --env staging", None),
        (
            "firebase deploy --project shop-preprod --only hosting",
            None,
        ),
        ("firebase deploy --project pre-prod", None),
        ("supabase functions deploy live-scores", None),
        ("npm ci --omit=dev --production", None),
        ("npm run build:production", None),
        ("wrangler deploy --env production --dry-run", None),
        ("docker build --target production .", None),
        (
            "vercel ${{ github.ref == 'refs/heads/main' && '--prod' || '' }}",
            None,
        ),
        ("echo vercel --prod", None),
        ("npm run test:deploy-production", None),
    ] {
        assert_eq!(to_production(text), wanted, "{text}");
    }
    let action = |uses, inputs: &[&str]| action_to_production(uses, inputs);
    assert_eq!(
        action("amondnet/vercel-action@v25", &["x", "--prod"]),
        Some((Live::Flag, true))
    );
    assert_eq!(
        action(
            "cloudflare/wrangler-action@v3",
            &["deploy --env production"]
        ),
        Some((Live::Named, true))
    );
    assert_eq!(action("cloudflare/wrangler-action@v3", &["deploy"]), None);
    assert_eq!(action("actions/checkout@v4", &["--prod"]), None);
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
        "./deploy.sh --health http://localhost:3000",
        "npm run deploy -- --check=http://127.0.0.1:3000",
        "docker push ghcr.io/o/localhost-tools",
        "wrangler deploy --var HOOK:http://localhost:1",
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
        "npm publish --registry http://localhost:4873",
        "kubectl apply --server=https://127.0.0.1:6443 -f k8s",
        "aws s3 sync dist s3://site --endpoint-url http://localhost:4566",
        "rsync -a out/ user@localhost:/srv",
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
