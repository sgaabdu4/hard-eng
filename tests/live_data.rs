mod command;
mod scratch;
mod support;

use serde_json::{Value, json};
use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

type Tested = Result<(), Box<dyn Error>>;

const LIVE: &str = "uses the production values";

fn git(dir: &Path, args: &[&str]) -> Tested {
    let out = hard_eng::work::tool_command(Path::new("git"), dir)
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(args)
        .output()?;
    assert!(out.status.success(), "git {args:?}: {:?}", out.stderr);
    Ok(())
}

/// A project whose branch `develop` holds one merged script.
fn project(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = project_files(name)?;
    tried(&root)?;
    Ok(root)
}

fn project_files(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = scratch::scratch(name)?;
    git(&root, &["init", "-q", "-b", "develop"])?;
    for (file, text) in [
        ("AGENTS.md", &*hard_eng::install::marked_block()),
        (
            "hard-eng.json",
            "{\"schema_version\": 1, \"base_branch\": \"develop\"}",
        ),
        (".gitignore", ".env*\nlocal/\n"),
        ("scripts/fix.ts", "export {};\n"),
        ("scripts/fix.sql", "delete from a where id = 1;\n"),
        (
            "package.json",
            "{\"scripts\": {\"build\": \"vite build\", \"fix\": \"tsx scripts/fix.ts\", \"again\": \"bun run fix\", \"fix-live\": \"tsx --env-file=.env.production scripts/fix.ts\", \"fix-sourced\": \"set -a && . ./.env.production && node scripts/fix.ts\", \"fix-assigned\": \"DOTENV_CONFIG_PATH=.env.production node -r dotenv/config scripts/fix.ts\", \"fix-again\": \"npm run fix-live\", \"fix-env\": \"env $(cat .env.production | xargs) node scripts/fix.ts\", \"fix-one\": \"DATABASE_URL=$(grep DATABASE .env.production) node scripts/fix.ts\", \"fix-mode\": \"NODE_ENV=production bun scripts/fix.ts\", \"fix-shell\": \"sh -c '. ./.env.production; node scripts/fix.ts'\", \"test-mode\": \"NODE_ENV=test bun scripts/fix.ts\", \"build-live\": \"env-cmd -f .env.production vite build\", \"fix-local\": \"tsx --env-file=.env.local scripts/fix.ts\"}}",
        ),
        ("environments/production.json", "{}"),
    ] {
        support::write(&root, file, text)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "base"])?;
    let base = "refs/remotes/origin/develop";
    git(&root, &["update-ref", base, "HEAD"])?;
    support::write(&root, ".env.production", "URL=x\n")?;
    support::write(&root, "local/own.ts", "export {};\n")?;
    Ok(root)
}

fn live(root: &Path, words: &[&str]) -> Result<(Option<i32>, String), Box<dyn Error>> {
    let mut child = command::program()?;
    let out = child.arg("live").args(words).current_dir(root).output()?;
    let text = [out.stdout, out.stderr].concat();
    Ok((out.status.code(), String::from_utf8(text)?))
}

/// Stores a trial for each script that the project has now, so that only the merge is judged.
fn tried(root: &Path) -> Tested {
    // Beside the project and with its name: the tests run at the same time.
    let mut name = root.file_name().ok_or("name")?.to_owned();
    name.push("-rows.json");
    let backup = root.with_file_name(name);
    std::fs::write(&backup, "[]\n")?;
    let backup = backup.to_str().ok_or("path")?;
    for script in [
        "scripts/fix.ts",
        "scripts/fix.js",
        "scripts/fix.py",
        "scripts/sitemap.mjs",
        "packages/api/scripts/fix.ts",
        "bun test",
    ] {
        if script == "bun test" || root.join(script).is_file() {
            let (code, text) = live(root, &["--script", script, "--reads"])?;
            assert_eq!(code, Some(0), "{text}");
        }
    }
    let words = [
        "--script",
        "scripts/fix.sql",
        "--rows",
        "1",
        "--backup",
        backup,
    ];
    let (code, text) = live(root, &words)?;
    assert_eq!(code, Some(0), "{text}");
    Ok(())
}

fn reason(command: &str, cwd: &Path) -> Result<Option<String>, Box<dyn Error>> {
    let input = json!({
        "session_id": "abc123",
        "prompt_id": "550e8400-e29b-41d4-a716-446655440000",
        "transcript_path": "/transcripts/abc123.jsonl",
        "cwd": cwd,
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": { "command": command },
        "tool_use_id": "toolu_01"
    });
    let mut child = command::program()?
        .arg("hook")
        .env("CLAUDE_PROJECT_DIR", cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut stdin = child.stdin.take().ok_or("stdin")?;
    stdin.write_all(input.to_string().as_bytes())?;
    drop(stdin);
    let out = child.wait_with_output()?;
    assert!(out.status.success(), "{command}");
    if out.stdout.is_empty() {
        return Ok(None);
    }
    let reply: Value = serde_json::from_slice(&out.stdout)?;
    let reason = reply.pointer("/hookSpecificOutput/permissionDecisionReason");
    let reason = reason.and_then(Value::as_str).ok_or("no reason")?;
    Ok(Some(reason.to_owned()))
}

fn judge(root: &Path, commands: &[&str], expected: Option<&str>) -> Tested {
    let mut wrong = Vec::new();
    for command in commands {
        let found = reason(command, root)?;
        let is_right = match (&found, expected) {
            (None, None) => true,
            (Some(reason), Some(part)) => reason.contains(LIVE) && reason.contains(part),
            _ => false,
        };
        if !is_right {
            wrong.push(format!("{command}\n  found {found:?}"));
        }
    }
    let count = wrong.len();
    assert!(
        wrong.is_empty(),
        "{count} not {expected:?}:\n{}",
        wrong.join("\n")
    );
    Ok(())
}

/// Each way in which a merged script gets the production values.
const RUNS: [&str; 34] = [
    "node --env-file=.env.production scripts/fix.ts",
    "node --env-file .env.production.local scripts/fix.ts",
    "bun --env-file=.env.production scripts/fix.ts",
    "bun run --env-file=.env.prod scripts/fix.ts",
    "npx tsx --env-file=.env.production scripts/fix.ts",
    "pnpm exec tsx --env-file=.env.live scripts/fix.ts",
    "npx dotenv -e .env.production -- tsx scripts/fix.ts",
    "dotenvx run -f .env.production -- node scripts/fix.ts",
    "env-cmd -f .env.production node scripts/fix.ts",
    "source .env.production && node scripts/fix.ts",
    "set -a; . ./.env.production; set +a; node scripts/fix.ts",
    "export $(grep -v '^#' .env.production | xargs) && node scripts/fix.ts",
    "env $(cat .env.production | xargs) node scripts/fix.ts",
    "URL=$(grep URL .env.production | cut -d= -f2-) python3 scripts/fix.ts",
    "DOTENV_CONFIG_PATH=.env.production node -r dotenv/config scripts/fix.ts",
    "bash -c 'source .env.production && node scripts/fix.ts'",
    "cd scripts && node --env-file=../.env.production fix.ts",
    "deno run --allow-net --env-file=.env.production scripts/fix.ts",
    "uv run --env-file .env.production python scripts/fix.ts",
    "dart run scripts/fix.ts --env-file=environments/production.json",
    "bun --env-file=.env.production run fix",
    "source .env.production && npm run again",
    "source .env.production && ./scripts/fix.ts",
    "source .env.production && psql \"$URL\" -f scripts/fix.sql",
    "source .env.production && psql \"$URL\" < scripts/fix.sql",
    "source .env.production && cat scripts/fix.sql | psql \"$URL\"",
    "source .env.production && node < scripts/fix.ts",
    "source .env.production && bash < scripts/fix.ts",
    "source .env.production && bun test",
    "source .env.production && bun fix",
    "eval \"$(cat .env.production)\"; node scripts/fix.ts",
    "op run --env-file=.env.production -- node scripts/fix.ts",
    "dotenv -c production -- node scripts/fix.ts",
    "NODE_ENV=production bun scripts/fix.ts",
];

#[test]
fn a_script_gets_production_values_only_when_it_is_merged() -> Tested {
    let root = project("live-merged")?;
    judge(&root, &RUNS, None)?;
    support::write(&root, "scripts/fix.ts", "export const a = 1;\n")?;
    judge(&root, &RUNS, Some("not committed"))?;
    git(&root, &["checkout", "-q", "-b", "task"])?;
    git(&root, &["commit", "-qam", "fix"])?;
    judge(&root, &RUNS, Some("not on `origin/develop`"))
}

#[test]
fn production_values_do_not_go_into_a_file_that_programs_read_by_themselves() -> Tested {
    let root = project("live-copied")?;
    let stopped = [
        "cp .env.production .env.local",
        "cp -f .env.production .env.local && node scripts/fix.ts",
        "cp ../main/.env.production.local ./.env",
        "mv .env.production .env",
        "ln -sf .env.production .env.local",
        "cat .env.production > .env.local",
        "grep URL .env.production >> .env.development",
        "sed 's/a/b/' .env.production | tee .env.local",
        "bash -c 'cp .env.production .env.local'",
        "ls; cat .env.production | grep URL | sort > .env.local",
        "cat < .env.production > .env.local",
        "dd if=.env.production of=.env.local",
        "{ cat .env.production; echo A=b; } > .env.local",
        "(cat .env.production; echo A=b) > .env.local",
    ];
    judge(
        &root,
        &stopped,
        Some("later commands would change live data"),
    )?;
    let passing = [
        "cp .env.example .env.local",
        "cp .env.production.example .env.local",
        "cp .env.local .env.production",
        "cp .env.production ../task/.env.production",
        "cp .env.production .env.production.bak",
        "cat .env.production > /tmp/names.txt",
        "grep -c URL .env.production; echo URL=x > .env.example",
        "echo 'values of .env.production' > .env.local",
        "cp environments/production.json /tmp/a.json",
        "diff -q .env.production .env.local",
        // The production file is only looked at.
        "ls -la .env.production; cat .env.example > .env.local",
        "ls -la .env.production && cat > .env.local <<EOF\nA=b\nEOF",
        "test -f .env.production; sed 's/a/b/' .env.example > .env.local",
        "git diff -- .env.production; cat .env.example | tee .env",
        "ls .env.production; { cat .env.example; echo A=b; } > .env.local",
        "{ test -f .env.production; cat .env.example; } > .env.local",
        "( ls .env.production; cat .env.example ) > .env.local",
        "git add .env.production && git commit -m x; cat .env.example > .env.local",
    ];
    judge(&root, &passing, None)
}

#[test]
fn a_change_that_names_its_own_branch_as_the_base_merges_no_script() -> Tested {
    let root = project("live-own-base")?;
    let default = "refs/remotes/origin/HEAD";
    let develop = "refs/remotes/origin/develop";
    git(&root, &["symbolic-ref", default, develop])?;
    judge(&root, &RUNS[..1], None)?;
    git(&root, &["checkout", "-q", "-b", "task"])?;
    let named = "{\"schema_version\": 1, \"base_branch\": \"task\"}";
    support::write(&root, "hard-eng.json", named)?;
    git(&root, &["commit", "-qam", "fix"])?;
    git(&root, &["update-ref", "refs/remotes/origin/task", "HEAD"])?;
    judge(&root, &RUNS[..1], Some("not on `origin/develop`"))
}

#[test]
fn a_script_that_no_commit_holds_never_gets_production_values() -> Tested {
    let root = project("live-inline")?;
    let inline = [
        "node --env-file=.env.production -e 'run()'",
        "node --env-file=.env.production --eval='run()'",
        "source .env.production && python3 -c 'run()'",
        "source .env.production && python3 - <<'EOF'\nrun()\nEOF",
        "echo 'run()' | bun --env-file=.env.production -",
        "deno eval --env-file=.env.production 'run()'",
        "source .env.production && psql \"$URL\" -c 'delete from a'",
        "source .env.production && psql \"$URL\" -c 'select delete_old_rows()'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.deleteMany({})'",
        "source .env.production && psql \"$URL\" <<'EOF'\nupdate a set b = 1;\nEOF",
    ];
    judge(&root, &inline, Some("stands in the command"))?;
    let ignored = ["node --env-file=.env.production local/own.ts"];
    judge(&root, &ignored, Some("Git ignores"))?;
    let own_folder = ["node --env-file=.env.production ./bin/none.js"];
    judge(&root, &own_folder, Some("cannot be read"))?;
    let missing = ["node --env-file=.env.production scripts/none.ts"];
    judge(&root, &missing, Some("cannot be read"))?;
    let outside = [
        "node --env-file=.env.production /etc/hostname",
        "node --env-file=.env.production ../../../../../../../../etc/hostname",
    ];
    judge(&root, &outside, Some("outside the repository"))?;
    let hidden = [
        "node --env-file=.env.production \"$script\"",
        "cd \"$folder\" && node --env-file=.env.production scripts/fix.ts",
    ];
    judge(&root, &hidden, Some("built at run time"))
}

#[test]
fn a_script_in_a_folder_below_is_found_in_the_package_above() -> Tested {
    let root = project("live-below")?;
    support::write(&root, "a/b/c.txt", "")?;
    let commands = ["cd a/b && source ../../.env.production && npm run fix"];
    judge(&root, &commands, Some("not committed"))
}

#[test]
fn a_run_with_other_values_and_a_command_that_runs_no_script_pass() -> Tested {
    let root = project("live-other")?;
    git(&root, &["checkout", "-q", "-b", "task"])?;
    support::write(&root, "scripts/fix.ts", "export const a = 1;\n")?;
    let commands = [
        "node scripts/fix.ts",
        "node --env-file=.env.local scripts/fix.ts",
        "node --env-file=.env.test scripts/fix.ts",
        "node --env-file=.env.preproduction scripts/fix.ts",
        "node --env-file=.env.non-production scripts/fix.ts",
        "node --env-file=.env.production.example scripts/fix.ts",
        "source .env && node scripts/fix.ts",
        "source .venv/bin/activate && python scripts/fix.ts",
        "bun --env-file=.env.production run build",
        "npx dotenv -e .env.production -- vite build",
        "npx dotenv -e .env.production -- npm run build",
        "ls -la .env.production",
        "grep -c . .env.production; node scripts/fix.ts",
        "node scripts/fix.ts products/production.ts",
        "source .env.production && node --version",
        "source .env.production && psql \"$URL\" -c 'select id from a'",
        "source .env.production && psql \"$URL\" -c 'select updated_at, deleted from a'",
        "source .env.production && psql \"$URL\" -c \"select replace(b, 'x', 'y') from a\"",
        "source .env.production && bun install",
        "bun --env-file=.env.production build src/a.ts",
        "source .env.production && dart analyze",
        "source .env.production && dart format .",
        "source .env.production && dart pub get",
        "source .env.production && dart compile exe scripts/a.dart",
        "source .env.production && node node_modules/vite/bin/vite.js build",
        "source .env.production && bash -n scripts/fix.sh",
        "source .env.production && node --check scripts/fix.ts",
        "git commit -m 'node --env-file=.env.production scripts/fix.ts'",
        "flutter build apk --dart-define-from-file=environments/production.json",
    ];
    judge(&root, &commands, None)?;
    let null = ["source .env.production && psql \"$URL\" < /dev/null"];
    judge(&root, &null, None)?;
    // Bun reads that file by itself, and here is none.
    std::fs::remove_file(root.join(".env.production"))?;
    let mode = [
        "NODE_ENV=production bun scripts/fix.ts",
        "NODE_ENV=production bun test",
    ];
    judge(&root, &mode, None)
}

#[test]
fn a_package_script_that_names_the_production_values_itself_is_judged_as_the_command_would_be()
-> Tested {
    let root = project("live-package")?;
    let commands = [
        "npm run fix-live",
        "/usr/local/bin/npm run fix-live",
        "npm run --silent fix-live",
        "pnpm fix-live",
        "yarn fix-live",
        "bun run fix-live",
        "bun fix-live",
        "npm run fix-sourced",
        "npm run fix-assigned",
        "npm run fix-again",
        "npm run fix-env",
        "npm run fix-one",
        "npm run fix-mode",
        "npm run fix-shell",
        "npm run build && npm run fix-live",
    ];
    judge(&root, &commands, None)?;
    support::write(&root, "scripts/fix.ts", "export const a = 1;\n")?;
    judge(&root, &commands, Some("not committed"))?;
    let other = [
        "npm run build-live",
        "npm run fix-local",
        "npm run test-mode",
        "npm run fix",
        "npm run none",
        "echo npm run fix-live",
    ];
    judge(&root, &other, None)
}

/// A workspace with one package, and scripts of other kinds, all merged.
fn workspace(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = workspace_files(name)?;
    tried(&root)?;
    Ok(root)
}

fn workspace_files(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = project_files(name)?;
    for (file, text) in [
        (
            "packages/api/package.json",
            "{\"name\": \"@shop/api\", \"scripts\": {\"repair\": \"tsx scripts/fix.ts\", \"pack\": \"vite build\"}}",
        ),
        ("packages/web/package.json", "{\"name\": \"web\"}"),
        ("packages/api/scripts/fix.ts", "export {};\n"),
        (
            "deno.json",
            "{\"tasks\": {\"mend\": \"deno run -A scripts/fix.ts\"}}",
        ),
        ("scripts/fix.js", "db.a.deleteMany({});\n"),
        ("scripts/fix.py", "print(1)\n"),
    ] {
        support::write(&root, file, text)?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "workspace"])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    support::write(&root, "config/.env.production", "URL=x\n")?;
    Ok(root)
}

/// Each package that a name can mean is judged, as under `pnpm -r run`.
#[test]
fn the_script_of_each_package_is_judged() -> Tested {
    let root = workspace_files("live-each-package")?;
    let loads = "require('dotenv').config({ path: '../../.env.production' });\n";
    for package in ["api", "web"] {
        support::write(
            &root,
            &format!("packages/{package}/package.json"),
            &format!(
                "{{\"name\": \"{package}\", \"scripts\": {{\"lw\": \"node load-{package}.js\"}}}}"
            ),
        )?;
    }
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "scripts"])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    tried(&root)?;
    for package in ["api", "web"] {
        support::write(
            &root,
            &format!("packages/{package}/load-{package}.js"),
            loads,
        )?;
    }
    // The folder's changes are told once, naming the first.
    let both = reason("pnpm -r run lw", &root)?.unwrap_or_default();
    assert!(
        both.contains(LIVE) && both.contains("load-api.js"),
        "{both}"
    );
    support::write(&root, "packages/api/load-api.js", "console.log(1);\n")?;
    git(&root, &["add", "-A", "packages/api"])?;
    git(&root, &["commit", "-q", "-m", "api"])?;
    let web = reason("pnpm -r run lw", &root)?.unwrap_or_default();
    assert!(web.contains("load-web.js"), "{web}");
    Ok(())
}

/// The commands pass while all is merged, and none does with an open change.
fn judged_by_the_change(root: &Path, commands: &[&str]) -> Tested {
    judge(root, commands, None)?;
    support::write(root, "scripts/fix.ts", "export const a = 1;\n")?;
    judge(root, commands, Some("not committed"))
}

#[test]
fn a_script_of_another_package_is_found_by_the_folder_or_the_filter() -> Tested {
    let root = workspace("live-workspace")?;
    let build = [
        "npx dotenv -e .env.production -- pnpm --filter api run pack",
        "npx dotenv -e .env.production -- npm run pack -w packages/api",
        "npx dotenv -e .env.production -- pnpm --filter web exec vite build",
    ];
    judge(&root, &build, None)?;
    let runs = [
        "npx dotenv -e .env.production -- pnpm --filter api run repair",
        "npx dotenv -e .env.production -- pnpm --filter @shop/api repair",
        "npx dotenv -e .env.production -- pnpm --filter './packages/**' run repair",
        "npx dotenv -e .env.production -- pnpm -r run repair",
        "npx dotenv -e .env.production -- pnpm -C packages/api repair",
        "npx dotenv -e .env.production -- npm run repair -w packages/api",
        "npx dotenv -e .env.production -- npm run repair --workspace=@shop/api",
        "npx dotenv -e .env.production -- npm run repair --workspaces",
        "npx dotenv -e .env.production -- npm --prefix packages/api run repair",
        "npx dotenv -e .env.production -- yarn workspace @shop/api repair",
        "npx dotenv -e .env.production -- yarn --cwd packages/api repair",
        "npx dotenv -e .env.production -- yarn workspaces run repair",
        "npx dotenv -e .env.production -- yarn workspaces foreach -A --include '*' run repair",
        "npx dotenv -e .env.production -- bun run --cwd packages/api repair",
        "npx dotenv -e .env.production -- bun --filter api repair",
        "npx dotenv -e .env.production -- bun run --filter '*' repair",
    ];
    judged_by_the_change(&root, &runs)?;
    judge(&root, &build, None)
}

/// The project with these scripts in its package, all merged.
fn with_scripts(name: &str, scripts: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = workspace_files(name)?;
    let text = format!("{{\"name\": \"top\", \"scripts\": {{{scripts}}}}}");
    support::write(&root, "package.json", &text)?;
    support::write(&root, "scripts/sitemap.mjs", "export {};\n")?;
    git(&root, &["add", "-A"])?;
    git(&root, &["commit", "-q", "-m", "scripts"])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    tried(&root)?;
    Ok(root)
}

#[test]
fn production_values_count_only_for_the_command_that_gets_them() -> Tested {
    let root = with_scripts(
        "live-one-command",
        r#""site": "env-cmd -f .env.production vite build", "map": "node scripts/sitemap.mjs",
        "build": "env-cmd -f .env.production vite build && node scripts/sitemap.mjs",
        "both": "npm run site && npm run map",
        "mode": "NODE_ENV=production bun run vite build; bun scripts/sitemap.mjs",
        "later": "vite build && env-cmd -f .env.production tsx scripts/fix.ts",
        "kept": "vite build && . .env.production && node scripts/fix.js",
        "shell": "dotenv -e .env.production -- bash -c \"node scripts/fix.js\"",
        "split": "dotenv -e .env.production -- env -S \"node scripts/fix.js\"",
        "said": ". .env.production && eval \"node scripts/fix.js\"",
        "shell-build": "dotenv -e .env.production -- bash -c \"vite build\"",
        "inner": "NODE_ENV=production npm run bare", "bare": "bun scripts/fix.ts""#,
    )?;
    let free = [
        "npm run build",
        "npm run both",
        "npm run shell-build",
        "npm run mode",
        "env-cmd -f .env.production vite build && node scripts/sitemap.mjs",
        "node --env-file=.env.production node_modules/x/cli.js; node scripts/fix.js",
        "npx dotenv -e .env.production -- vite build && npm run map",
        "node scripts/fix.js && npx dotenv -e .env.production -- vite build",
    ];
    let runs = [
        "npm run later",
        "npm run kept",
        "npm run inner",
        "npm run shell",
        "npm run split",
        "npm run said",
        "npm run site && . .env.production && npm run map",
        "npx dotenv -e .env.production -- bash -c 'node scripts/fix.js'",
        "npx dotenv -e .env.production -- npm run map",
    ];
    judged_by_the_change(&root, &runs)?;
    judge(&root, &free, None)
}

#[test]
fn the_words_after_a_package_script_belong_to_its_text() -> Tested {
    let root = with_scripts(
        "live-words-after",
        r#""with-prod": "dotenv -e .env.production --", "fix": "pnpm with-prod tsx scripts/fix.ts",
        "again": "npm run again -- a", "build": "pnpm with-prod vite build""#,
    )?;
    let runs = [
        "pnpm with-prod tsx scripts/fix.ts",
        "pnpm run with-prod tsx scripts/fix.ts",
        "yarn with-prod tsx scripts/fix.ts",
        "bun run with-prod tsx scripts/fix.ts",
        "bun with-prod tsx scripts/fix.ts",
        "npm run with-prod -- tsx scripts/fix.ts",
        "npm run with-prod --silent -- tsx 'scripts/fix.ts'",
        "npm run with-prod tsx scripts/fix.ts",
        "npm run fix",
    ];
    judged_by_the_change(&root, &runs)?;
    let free = [
        "pnpm with-prod vite build",
        "npm run build",
        "npm run again",
        "npm run with-prod",
    ];
    judge(&root, &free, None)
}

#[test]
fn a_program_that_sets_variables_and_the_scripts_around_a_script_are_read() -> Tested {
    let root = with_scripts(
        "live-around",
        r#""fix": "tsx --env-file=.env.production scripts/fix.ts",
        "pretidy": "npm run fix", "tidy": "echo done", "postclean": "npm run fix", "clean": "echo done",
        "cross": "cross-env NODE_ENV=production bun scripts/fix.ts", "plain": "echo done""#,
    )?;
    let runs = [
        "cross-env NODE_ENV=production bun scripts/fix.ts",
        "npm run cross",
        "npx cross-env NODE_ENV=production bun scripts/fix.ts",
        "npx cross-env DOTENV_CONFIG_PATH=.env.production node -r dotenv/config scripts/fix.ts",
        "cross-env-shell NODE_ENV=production \"echo a && bun scripts/fix.ts\"",
        "npx dotenv -e .env.production -- cross-env A=1 tsx scripts/fix.ts",
        "npm run tidy",
        "bun run clean",
        "node --run fix",
        "node --run=fix",
    ];
    judged_by_the_change(&root, &runs)?;
    let free = [
        "cross-env NODE_ENV=test bun scripts/fix.ts",
        "cross-env NODE_ENV=production vite build",
        "npm run plain",
        "node --run plain",
    ];
    judge(&root, &free, None)
}

#[test]
fn a_package_script_that_goes_into_a_folder_is_looked_up_there() -> Tested {
    let root = with_scripts(
        "live-into-folder",
        r#""api": "cd packages/api && dotenv -e ../../config/.env.production -- npm run repair",
        "pack": "tsx --env-file=.env.production scripts/fix.ts", "pack:api": "cd packages/api && npm run pack""#,
    )?;
    judged_by_the_change(&root, &["npm run api", "npm run pack"])?;
    judge(&root, &["npm run pack:api"], None)
}

#[test]
fn a_file_of_statements_is_found_in_each_spelling() -> Tested {
    let root = workspace("live-statements")?;
    let reads = [
        "source .env.production && psql \"$URL\" -Xc 'select id from a'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.find({})'",
        "source .env.production && psql \"$URL\" -c 'copy (select row_to_json(t) from a t) to stdout'",
        "source .env.production && psql \"$URL\" -c '\\copy (select id from a) to before.csv csv header'",
        "source .env.production && psql \"$URL\" -c 'copy a (id, b) to stdout'",
    ];
    judge(&root, &reads, None)?;
    let writes = [
        "source .env.production && psql \"$URL\" -c 'copy a from stdin'",
        "source .env.production && psql \"$URL\" -c 'copy (delete from a returning id) to stdout'",
        "source .env.production && psql \"$URL\" -c \"copy a to program 'sh'\"",
        "source .env.production && psql \"$URL\" -c 'copy (select 1) to stdout; delete from a'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.remove({})'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.bulkWrite([])'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.findOneAndDelete({})'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.findOneAndUpdate({}, {})'",
        "source .env.production && mongosh \"$URL\" --eval 'db.a.findAndModify({})'",
        "source .env.production && mariadb app -e 'delete from a'",
    ];
    judge(&root, &writes, Some("stands in the command"))?;
    let runs = [
        "source .env.production && psql \"$URL\" -1f scripts/fix.sql",
        "source .env.production && psql \"$URL\" -Xqf scripts/fix.sql",
        "source .env.production && psql \"$URL\" -fscripts/fix.sql",
        "source .env.production && psql \"$URL\" -c '\\i scripts/fix.sql'",
        "source .env.production && psql \"$URL\" <<'EOF'\n\\ir scripts/fix.sql\nEOF",
        "source .env.production && mysql app -e 'source scripts/fix.sql'",
        "source .env.production && mysql app -e '\\. scripts/fix.sql'",
        "source .env.production && mariadb app < scripts/fix.sql",
        "source .env.production && mongosh \"$URL\" scripts/fix.js",
        "source .env.production && mongosh \"$URL\" --file scripts/fix.js",
    ];
    judged_by_the_change(&root, &runs)?;
    judge(&root, &reads, None)
}

#[test]
fn the_mode_for_production_and_deno_are_followed_in_each_form() -> Tested {
    let root = workspace("live-forms")?;
    let runs = [
        "NODE_ENV=production bun run scripts/fix.ts",
        "NODE_ENV=production bun run fix",
        "export NODE_ENV=production; bun scripts/fix.ts",
        "export NODE_ENV=production && bun run fix",
        "deno -A --env-file=.env.production scripts/fix.ts",
        "source .env.production && deno task mend",
        "source .env.production && deno task fix",
    ];
    judged_by_the_change(&root, &runs)?;
    let other = [
        "NODE_ENV=production bun run build",
        "export NODE_ENV=test; bun scripts/fix.ts",
        "NODE_ENV=production node scripts/fix.ts",
        "deno fmt --env-file=.env.production",
        "source .env.production && deno check scripts/fix.ts",
    ];
    judge(&root, &other, None)
}

#[test]
fn the_path_of_the_file_with_values_is_not_taken_for_the_script() -> Tested {
    let root = workspace("live-value-path")?;
    let runs = [
        "uv run --env-file config/.env.production scripts/fix.py",
        "uv run --env-file=config/.env.production scripts/fix.py",
        "uv run --env-file config/.env.production --with ./lib python scripts/fix.py",
        "npx dotenv -e ./.env.production node scripts/fix.js",
        "npx env-cmd -f ./.env.production node scripts/fix.js",
        "npx env-cmd -f ./config/.env.production -- node scripts/fix.js",
        "cd packages/api/scripts && source ../../../.env.production && npm run repair",
    ];
    judged_by_the_change(&root, &runs)
}

/// The shell reads the file for one word of the call, so the program gets its values.
#[test]
fn an_address_that_the_call_itself_reads_from_the_production_file_counts() -> Tested {
    let root = workspace("live-read-in-call")?;
    let address = "$(grep DATABASE_URL .env.production | cut -d= -f2-)";
    let filled = |commands: &[&str]| -> Vec<String> {
        let all = commands.iter();
        all.map(|command| command.replace("@", address)).collect()
    };
    let runs = filled(&[
        "psql \"@\" -f scripts/fix.sql",
        "psql -f scripts/fix.sql @",
        "psql -d \"@\" -f scripts/fix.sql",
        "psql --dbname=\"@\" -f scripts/fix.sql",
        "psql \"@\" < scripts/fix.sql",
        "cat scripts/fix.sql | psql \"@\"",
        "psql \"`cat .env.production`\" -f scripts/fix.sql",
        "psql \"$(< .env.production)\" -f scripts/fix.sql",
        "timeout 60 psql \"@\" -f scripts/fix.sql",
        "bun scripts/fix.ts \"@\"",
    ]);
    let runs: Vec<&str> = runs.iter().map(String::as_str).collect();
    judged_by_the_change(&root, &runs)?;
    let texts = filled(&[
        "psql \"@\" -c 'delete from a'",
        "mongosh \"@\" --eval 'db.a.deleteMany({})'",
        "mysql -p\"@\" app -e 'delete from a'",
    ]);
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    judge(&root, &texts, Some("stands in the command"))?;
    let other = filled(&[
        "psql \"@\" -c 'select 1'",
        "echo \"@\"",
        "psql \"$URL\" -f scripts/env-production.sql",
        "psql \"$URL\" -c \"delete from a where name = '.env.production'\"",
        "psql \"$(grep DATABASE_URL .env.staging)\" -f scripts/fix.sql",
        "echo '@'; psql \"$URL\" -f scripts/fix.sql",
    ]);
    let other: Vec<&str> = other.iter().map(String::as_str).collect();
    judge(&root, &other, None)
}

/// A build with public values in a file that the base branch holds.
#[test]
fn a_production_file_that_the_base_holds_gives_bun_no_live_values() -> Tested {
    let root = project("live-mode-merged")?;
    let runs = ["NODE_ENV=production bun scripts/fix.ts", "npm run fix-mode"];
    git(&root, &["commit", "-q", "--allow-empty", "-m", "work"])?;
    judge(&root, &runs, Some("not on `origin/develop`"))?;
    git(&root, &["add", "-f", ".env.production"])?;
    git(&root, &["commit", "-q", "-m", "values"])?;
    judge(&root, &runs, Some("not on `origin/develop`"))?;
    let base = "refs/remotes/origin/develop";
    git(&root, &["update-ref", base, "HEAD"])?;
    git(&root, &["commit", "-q", "--allow-empty", "-m", "more"])?;
    judge(&root, &runs, None)?;
    let named = "bun --env-file=.env.production scripts/fix.ts";
    judge(&root, &[named], Some("not on `origin/develop`"))?;
    // An edit that no commit holds can be a live address.
    support::write(&root, ".env.production", "URL=y\n")?;
    judge(&root, &runs, Some("uses the production values"))?;
    git(&root, &["checkout", "-q", "--", ".env.production"])?;
    support::write(&root, ".env.production.local", "URL=y\n")?;
    judge(&root, &runs, Some("`.env.production.local`"))
}

/// A project whose merged script no trial covers yet: its text is new.
fn untried(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let root = project(name)?;
    merge(&root, "scripts/fix.ts", "export const now = 1;\n")?;
    Ok(root)
}

fn merge(root: &Path, file: &str, text: &str) -> Tested {
    support::write(root, file, text)?;
    git(root, &["add", "-A"])?;
    git(root, &["commit", "-q", "-m", "work"])?;
    git(root, &["update-ref", "refs/remotes/origin/develop", "HEAD"])
}

const RUN: &str = "node --env-file=.env.production scripts/fix.ts";
const PACKED: &str = "npm run fix-live";

#[test]
fn a_merged_script_needs_a_trial_and_a_backup_that_is_there() -> Tested {
    let root = untried("live-trial")?;
    judge(&root, &[RUN, PACKED], Some("changed after its trial"))?;
    let backup = scratch::scratch("live-trial-rows")?.join("rows.json");
    let named = backup.to_str().ok_or("path")?;
    let words = [
        "--script",
        "scripts/fix.ts",
        "--rows",
        "12",
        "--backup",
        named,
    ];
    let (code, text) = live(&root, &words)?;
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("is not there or is empty"), "{text}");
    std::fs::write(&backup, "")?;
    assert_eq!(live(&root, &words)?.0, Some(1));
    std::fs::write(&backup, "[{\"id\": 1}]\n")?;
    let (code, text) = live(&root, &words)?;
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("a trial of 12 rows"), "{text}");
    judge(&root, &[RUN, PACKED], None)?;
    std::fs::write(&backup, "[]\n")?;
    judge(&root, &[RUN, PACKED], Some("is gone or has another size"))?;
    std::fs::remove_file(&backup)?;
    judge(&root, &[RUN], Some("--backup <file>`"))
}

#[test]
fn a_script_with_no_trial_gets_production_values_only_for_its_dry_run() -> Tested {
    let root = project("live-dry")?;
    merge(&root, "scripts/new.ts", "export {};\n")?;
    let run = "node --env-file=.env.production scripts/new.ts";
    let told = "no trial of `scripts/new.ts` is stored";
    let dry = format!("{run} --dry-run");
    judge(&root, &[run], Some(told))?;
    judge(&root, &[&dry], None)?;
    judge(&root, &[&format!("{dry}; {run}")], Some(told))?;
    // From a folder below, the script is named from there or from the top.
    for (folder, script) in [("scripts", "new.ts"), ("scripts", "scripts/new.ts")] {
        let words = ["--script", script, "--reads"];
        let (code, text) = live(&root.join(folder), &words)?;
        assert_eq!(code, Some(0), "{text}");
        assert!(text.contains("`scripts/new.ts`"), "{text}");
    }
    judge(&root, &[run], None)
}

#[test]
fn a_file_of_statements_that_changes_rows_is_no_reading_script() -> Tested {
    let root = project("live-statement-kind")?;
    let (code, text) = live(&root, &["--script", "scripts/fix.sql", "--reads"])?;
    assert_eq!(code, Some(1), "{text}");
    merge(&root, "scripts/look.sql", "select id from a;\n")?;
    let run = "source .env.production && psql \"$URL\" -f scripts/look.sql";
    judge(&root, &[run], Some("no trial"))?;
    let (code, text) = live(&root, &["--script", "scripts/look.sql", "--reads"])?;
    assert_eq!(code, Some(0), "{text}");
    judge(&root, &[run], None)
}

#[test]
fn a_program_that_migrates_a_database_is_judged_as_a_script() -> Tested {
    let root = project("live-migrate")?;
    let runs = [
        "npx dotenv -e .env.production -- prisma migrate deploy",
        "npx dotenv -e .env.production -- npx prisma db push",
        "npx dotenv -e .env.production -- prisma migrate dev",
        "source .env.production && bunx prisma db execute --file a.sql",
    ];
    judge(&root, &runs, Some("no trial of `prisma` is stored"))?;
    let free = [
        "npx dotenv -e .env.production -- prisma generate",
        "npx dotenv -e .env.local -- prisma migrate deploy",
        "npx prisma migrate deploy",
    ];
    judge(&root, &free, None)?;
    let (code, text) = live(&root, &["--script", "prisma", "--reads"])?;
    assert_eq!(code, Some(0), "{text}");
    judge(&root, &runs, None)?;
    support::write(&root, "scripts/fix.ts", "export const a = 1;\n")?;
    judge(&root, &runs, Some("not committed"))
}

#[test]
fn an_older_version_of_a_merged_script_does_not_run() -> Tested {
    let root = project("live-behind")?;
    merge(&root, "scripts/fix.ts", "export const now = 1;\n")?;
    git(&root, &["checkout", "-q", "--detach", "HEAD^"])?;
    judge(&root, &[RUN], Some("is an older version"))
}

#[test]
fn a_wrong_live_command_line_is_refused_with_its_usage() -> Tested {
    let root = project("live-words")?;
    for words in [
        &["--script", "scripts/fix.ts"][..],
        &[
            "--script",
            "scripts/fix.ts",
            "--rows",
            "many",
            "--backup",
            "a",
        ],
        &["--script", "", "--reads"],
        &["--reads"],
    ] {
        let (code, text) = live(&root, words)?;
        assert_eq!(code, Some(2), "{words:?} {text}");
        assert!(text.contains("usage: hard-eng live --script"), "{text}");
    }
    let (code, text) = live(&root, &["--script", "scripts/none.ts", "--reads"])?;
    assert_eq!(code, Some(1), "{text}");
    Ok(())
}

#[test]
fn a_package_script_that_changes_what_runs_outside_is_refused_by_its_name() -> Tested {
    let root = project_files("live-named")?;
    let scripts = json!({ "scripts": {
        "deploy": "vite build && wrangler deploy",
        "db": "wrangler d1 migrations apply shop --remote",
        "db:all": "bun run db",
        "push": "npx supabase db push",
        "shell": "bash -c 'fly deploy'",
        "release": "tsc",
        "postrelease": "vercel --prod",
        "carried": "dotenv -e .env.production -- wrangler deploy",
        "db:local": "wrangler d1 migrations apply shop --local",
        "try": "wrangler deploy --dry-run",
        "say": "echo wrangler deploy",
        "dev": "wrangler dev",
    }});
    support::write(&root, "package.json", &scripts.to_string())?;
    let stopped = [
        "bun run deploy",
        "npm run db",
        "pnpm db:all",
        "yarn push",
        "npm run shell",
        "npm run carried",
        "npm run release",
        "cd scripts && bun run deploy",
        "pnpm deploy",
        "pnpm deploy --prod",
        "pnpm deploy -r",
        "pnpm deploy --filter= --prod",
    ];
    for command in stopped {
        let why = reason(command, &root)?.ok_or(command)?;
        assert!(
            why.contains("changes what runs outside this machine"),
            "{why}"
        );
    }
    let free = [
        "bun run db:local",
        "npm run try",
        "npm run say",
        "bun dev",
        "bun run missing",
        "pnpm --filter api deploy --prod /tmp/out",
        "pnpm deploy --filter=api --prod /tmp/out",
        "pnpm deploy --filter api --prod /tmp/out",
        "pnpm deploy --prod /tmp/out -F api",
        "pnpm deploy --filter-prod=api /tmp/out",
        "pnpm --filter-prod=api deploy /tmp/out",
        "cd ~/other && npm run deploy",
        "cd \"$OTHER\" && npm run deploy",
    ];
    judge(&root, &free, None)
}

const PRINTS: &str = "prints the production values";

fn refused_as_printing(root: &Path, commands: &[&str]) -> Tested {
    let mut wrong = Vec::new();
    for command in commands {
        let found = reason(command, root)?;
        if !found
            .as_deref()
            .is_some_and(|reason| reason.contains(PRINTS))
        {
            wrong.push(format!("{command}\n  found {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "not refused:\n{}", wrong.join("\n"));
    Ok(())
}

#[test]
fn a_command_that_prints_production_values_into_the_log_is_refused() -> Tested {
    let root = project("live-printed")?;
    support::write(
        &root,
        "config/environments/production.rb",
        "Rails.application.configure do\nend\n",
    )?;
    support::write(&root, "environments/production/main.tf", "locals {}\n")?;
    support::write(&root, ".env.production.local", "URL=y\n")?;
    // Each printed file is told at once.
    let both = reason("cat .env.production .env.production.local", &root)?;
    let both = both.unwrap_or_default();
    assert!(
        both.contains("`.env.production`") && both.contains("`.env.production.local`"),
        "{both}"
    );
    let copied = reason(
        "cat .env.production && cp .env.production .env.local",
        &root,
    )?;
    let copied = copied.unwrap_or_default();
    assert!(
        copied.contains(PRINTS) && copied.contains("into `.env.local`"),
        "{copied}"
    );
    let printing = [
        "cat .env.production",
        // An exec may change each output, so a redirect done before it no longer counts.
        "xxd -ps .env.production",
        "env -uCI cat .env.production",
        // An output number no redirect here opened may come from a script before.
        ". ./setup.sh; cat .env.production >&3",
        "grep URL < .env.production",
        "jq -f p.jq < .env.production",
        "jq -nR input < .env.production",
        "{ eval 'exec 1>&2'; cat .env.production; } >/dev/null",
        "{ . ./setup.sh; cat .env.production; } >/dev/null",
        "{ command -p exec 1>&2; cat .env.production; } >/dev/null",
        "{ command eval 'exec 1>&2'; cat .env.production; } >/dev/null",
        "{ builtin source ./setup.sh; cat .env.production; } >/dev/null",
        "f() { exec 1>&2; }; { f; cat .env.production; } >/dev/null",
        "for i in 1 2; do cat .env.production; exec 1>&2; done 2>&1 >/dev/null",
        "xxd -offset 0 .env.production",
        // Only the printer's own redirects count, not one around other commands too.
        "if true; then cat .env.production; fi > /dev/null",
        "{ time exec 1>&2; cat .env.production; } >/dev/null",
        "e=eval; { $e 'exec 1>&2'; cat .env.production; } 2>&1 >/dev/null",
        "cat .env.production && ls 2>/dev/null | wc -l",
        "sed -n '/URL/w/dev/stderr' .env.production >/dev/null",
        "cat .env.production > ../../dev/stdout",
        "uniq .env.production ../../dev/stderr",
        "sed -n 'w ../../dev/stderr' .env.production >/dev/null",
        "cat /dev/stdin < .env.production",
        "cat /dev/./stdin < .env.production",
        "cat /proc/thread-self/fd/0 < .env.production",
        "cat scripts/../../../dev/stdin < .env.production",
        "cat .env.production > ~/../../dev/stdout",
        "(cat .env.production)0>/dev/null",
        "awk '{print | \"cat 1>&2\"}' .env.production >/dev/null",
        "cat 0<.env.production",
        "jq -n --args -f .env.production",
        "sort --files0-from=.env.production",
        // An error that quotes the file goes to the error output.
        "sort -o out --files0-from=.env.production",
        "jq -n -f .env.production >/dev/null",
        "sed -n 'w /tmp/../dev/stderr' .env.production >/dev/null",
        "awk '{print | c}' .env.production >/dev/null",
        "awk '{system (\"true\")}' .env.production >/dev/null",
        "gawk -dF '{print}' .env.production",
        // The last part of a pipeline writes to the log.
        "ls | head .env.production",
        "awk -f .env.production /dev/null",
        "sed -i 'w /dev/stderr' .env.production",
        "cat <<EOF .env.production>/dev/stdout\nx\nEOF",
        "cat <<EOF .env.production >&2\nx\nEOF",
        "cat <<EOF .env.production >/dev/tty\nx\nEOF",
        "cat <<EOF .env.production >/dev/null 1>&2\nx\nEOF",
        "{ $(printf exec) 1>&2; cat .env.production; } >/dev/null",
        "cat .env.production > /dev/stdin",
        "sed -i --debug 'w /dev/stderr' .env.production 2>/dev/null",
        "sed -i -e 'w /dev/stdout' -e 'w /dev/stderr' .env.production 2>/dev/null",
        "sed -n 'w/tmp/../dev/stderr' .env.production >/dev/null",
        // A script from a file is not read.
        "sed -i -f fix.sed .env.production",
        "awk -f fix.awk .env.production > /dev/null",
        "uniq .env.production {a}>/dev/null",
        "{a}>/dev/null cat .env.production",
        "cat <<EOF x >/dev/null; cat .env.production\nx\nEOF",
        "sort -c .env.production >/dev/null",
        // A number no redirect opened counts as the log, in a script too.
        "sed -i 's/x/y/w /dev/fd/10' .env.production",
        "xxd --R always .env.production",
        "sort -o /dev/fd/3 .env.production 3>&1",
        "uniq .env.production /dev/fd/3 3>&1",
        "cat .env.production > /proc/thread-self/fd/1",
        "xxd -Ralways .env.production",
        "xxd -i -nsecrets .env.production",
        "awk '{print}' OFS=, < .env.production",
        "awk --exec=p.awk .env.production",
        "sort -o /dev/stderr .env.production > /dev/null",
        "uniq .env.production /dev/stderr > /dev/null",
        "xxd .env.production /dev/tty > /dev/null",
        "{ cat .env.production - <<EOF >&2\nx\nEOF\n} > /dev/null",
        "diff .gitignore - < .env.production",
        "xxd -cols 16 .env.production",
        "{ command exec 1>&2; cat .env.production; } > /dev/null",
        "{ \\exec 1>&2; cat .env.production; } > /dev/null",
        "cat .env.production {a[1]}>/dev/null",
        "sed -i 'w /dev///stdout' .env.production",
        "sed -n 'w /dev/stderr' .env.production > /tmp/x",
        "awk '{print > \"/dev/stderr\"}' .env.production > /tmp/x",
        "cat .env.production {a_name_longer_than_sixty_four_letters_to_look_back_over_and_more}>/dev/null",
        "cat .env.production >/dev/null 1<&2",
        "(exec >/dev/null; cat .env.production)",
        "exec >/dev/null 2>&1; cat .env.production",
        "exec >/dev/null; cat .env.production",
        "exec >/tmp/run.log && cat .env.production",
        "exec 1>/tmp/x && cat .env.production",
        "exec &>/dev/null; cat .env.production >&2",
        "sed -i 'w/dev/stdout' .env.production",
        "exec 3>&1 && cat .env.production >&3",
        "exec >/dev/null; { exec 1>&2; }; cat .env.production",
        "exec >/dev/null; >&2 exec; cat .env.production",
        "{ exec 1>&2; cat .env.production; } > /dev/null",
        "exec >/dev/null; (exec 1>&2; cat .env.production)",
        "if true; then exec 1>&2; cat .env.production; fi >/dev/null",
        "grep --binary URL .env.production",
        "sed -i --debug s/a/a/ .env.production",
        "gawk -i inplace 1 .env.production",
        "xxd -R never .env.production",
        "exec >/dev/null 2>logs/err.log; cat .env.production",
        "exec >/dev/null 2>&3; cat .env.production",
        "exec </nonexist/in >/dev/null; cat .env.production",
        "exec 2>/dev/tty >/dev/null; cat .env.production",
        "cd nosuch; cat .env.production",
        // A redirect around the printer does not count, nor does a cd's folder an earlier
        // command makes: the folder is judged as it is now.
        "{ cat .env.production; } >/dev/null",
        "mkdir -p out && cd out && cat .env.production",
        "mkdir -p out; cd out; cat .env.production",
        "f() { cat .env.production; } >/dev/null",
        "{ cat .env.production; }>/tmp/x.txt",
        "{ cat .env.production; } > /tmp/x",
        "(cat .env.production) > /tmp/x",
        "for i in 1; do cat .env.production; done > /tmp/x",
        "case x in x) cat .env.production;; esac > /dev/null",
        "{ cat .env.production; } 1>&2 > /dev/null",
        "( cat .env.production ) >&2 >/tmp/z",
        "{ cat .env.production >&2; } 2>/tmp/x",
        "{ cat .env.production >&2; } &>/dev/null",
        "true <<EOF; cat .env.production\nx\nEOF",
        "head -5c .env.production",
        "jq --indent 2 --args -f .env.production",
        // A here-document's line with more words is read with no redirect.
        "cat <<EOF .env.production >&2-\nx\nEOF",
        "cat <<EOF - <.env.production\nx\nEOF",
        "diff - <<EOF .env.production > /tmp/o\nA=1\nEOF",
        "cd scripts; cd -; cat .env.production",
        "sed -i 's/x/y/w /dev/stdout' .env.production",
        "exec >/dev/nul; cat .env.production",
        "exec >/tmp/run.log; cat .env.production",
        "grep --regex=URL .env.production",
        "sed --expr=p -n .env.production",
        "awk --so='{print}' .env.production",
        "true || exec >/dev/null; cat .env.production",
        "[ -t 1 ] && exec >/tmp/run.log 2>&1; cat .env.production",
        "sort --check=d .env.production",
        "cat .env.production 0>/dev/null",
        "{ cat .env.production; } 0>/dev/null",
        "exec > ./run.log; cat .env.production",
        "cat .env.production >&2-",
        "cat .env.production {fd}>out.txt",
        "sort -o //dev/stdout .env.production",
        "uniq .env.production //dev/stdout",
        "jq -n -r '$a' --args --rawfile a .env.production",
        "jq -R prog.jq -f .env.production",
        "exec >/tmp/log; cat .env.production",
        "exec >&3; cat .env.production",
        ">/dev/null cat .env.production >&2",
        "cat .env.production > //dev/stdout",
        "cat .env.production > /dev/./stdout",
        "exec > \"$LOG\"; cat .env.production",
        "exec > .; cat .env.production",
        "exec > scripts; cat .env.production",
        "exec > /tmp/$X/; cat .env.production",
        "exec > \"\"; cat .env.production",
        "grep URL .env.production",
        "grep -- URL .env.production",
        "grep -e URL .env.production",
        "grep -eURL .env.production",
        "grep -e .gitignore .env.production",
        "head -n 3 .env.production",
        "tail .env.production",
        "tac .env.production",
        "nl .env.production",
        "sed -n p .env.production",
        "sed -f/tmp/x.sed .env.production",
        "awk '{print}' .env.production",
        "awk -F= '{print $2}' .env.production",
        "diff .env.production .env.example",
        "cat < .env.production",
        "cut -d= -f2 .env.production",
        "cut -d= -f1 .env.production",
        "base64 .env.production",
        "xxd .env.production",
        "od -c .env.production",
        "strings .env.production",
        "sort .env.production",
        "sort -c .env.production",
        "uniq .env.production",
        "jq -R . .env.production",
        "cat .env.production 2>/dev/null",
        "cat .env.production > /dev/stderr",
        "cat .env.production >/dev/fd/2",
        "cat .env.production > /proc/self/fd/1",
        "cat .env.production > /tmp/x >&2",
        "cat .env.production > /tmp/x 1>&2",
        "{ cat .env.production >&2; } > /dev/null",
        "{ cat .env.production; } > /dev/stderr",
        "cd scripts && cat ../.env.production",
        "timeout 5 cat .env.production",
        "command cat .env.production",
        "nice cat .env.production",
        "env -i cat .env.production",
        "cat ./.env.production",
        "cat .//.env.production",
        "cat .env.example; cat .env.production",
        "diff --from-file .env.production .gitignore",
        "diff --from-file=.env.production .gitignore",
        "diff --context .env.production .gitignore",
        "od -c -w .env.production",
        "cut -s -d= -f1 -d: .env.production",
        "cat .env.production >&2 2>/tmp/x",
        "exec > /tmp/log; exec > /dev/tty; cat .env.production",
        "(exec > /dev/null); cat .env.production",
        "f() { exec > /dev/null; }; cat .env.production",
        "if false; then exec > /dev/null; fi; cat .env.production",
        "cat .env.production && ls > /dev/null",
        "exec > /dev/null & cat .env.production",
        "uniq .env.production -",
        "jq -n --rawfile v .env.production '$v'",
        "cut -s -d= -f1 .env.production",
        "cat .env.pro\\\nduction",
        "exec > logs/run.log 2>&1; cat .env.production",
        "(cd scripts); cat .env.production",
    ];
    refused_as_printing(&root, &printing)?;
    let quiet = [
        "env -C /tmp cat .env.production",
        "env -u CI -C /tmp cat .env.production",
        "cat .env.production >/dev/null 3>&1",
        "grep URL .gitignore < .env.production",
        "exec 2>/dev/null; cat .env.production > /tmp/x",
        "cat .env.production >/dev/fd/$fd",
        "cat .env.production +0>/dev/null",
        "jq -n -f .env.production 2>/dev/null",
        "sed -n 'w /tmp/dev/stderr' .env.production >/dev/null",
        "awk 'a || b' .env.production > /tmp/o",
        "awk -F'|' '{print $1}' .env.production > /tmp/o",
        "awk -F= '{print $1 \"|\" $2}' .env.production > /tmp/o",
        "awk '{print sprintf(\"%s|%s\", $1, $2)}' .env.production > /tmp/o",
        "sed -i 's|LOG_FILE=/dev/stdout|LOG_FILE=/var/log/app.log|' .env.production",
        "sed -i 'w /dev/stderr' .env.production 2>/dev/null",
        "echo URL | grep -F -f - .env.production >/dev/null && echo found",
        "awk '{print}' /dev/stdin < .env.production > /tmp/o",
        "cat .env.production {a}>/dev/null >/dev/null",
        "cat - {a}<.env.production",
        "cat 3<.env.production",
        "awk '/^(A|B)_/ {print $1}' .env.production > /tmp/o",
        "sort -c .env.production 2>/dev/null",
        // What a substitution among its words runs is no other command of this shell.
        "diff .env.production <(echo) >/tmp/x",
        "X=$(date) cat .env.production >/tmp/x",
        "diff .env.production <(echo) | head",
        // The shell pipes a group or an `if` as a whole.
        "{ cat .env.production; echo; } | wc -l",
        "if true; then cat .env.production; echo; fi | grep -c URL",
        "xxd -cols 16 .env.production /tmp/o",
        "sed -i 's/a/b/w /tmp/dev/stdout' .env.production",
        "{ exec 2>/dev/null; cat .env.production > /tmp/x; } >/dev/null",
        "diff .env.production - <<EOF >/dev/null\nx\nEOF",
        "sort -o /dev/stderr .env.production 2> /dev/null",
        "sed -n 'w /dev/stderr' .env.production 2>/dev/null >/dev/null",
        "sed -n 'w /dev/stdout' .env.production > /tmp/x",
        "diff --br .env.production .gitignore",
        "grep --binary -c URL .env.production",
        "cat .env.production 01>/dev/null",
        "sort --out=/tmp/x.txt .env.production",
        "grep --cou URL .env.production",
        "cat .env.production 2>&1-",
        "sort --check=q .env.production",
        "cat .env.production >&-",
        "cat .env.production 1>&-",
        "cat .env.production 1<>/dev/null",
        "grep -c URL .env.production",
        "grep -q URL .env.production && echo yes",
        "grep -l URL .env.production",
        "wc -l .env.production",
        "ls -la .env.production",
        "test -f .env.production",
        "cat .env.example",
        "cat .env.production > /tmp/names.txt",
        "cat .env.production > /tmp/x; echo done",
        "cat environments/production.json",
        "grep -e .env.production .gitignore",
        "grep -E '.env.production' .gitignore",
        "grep -A 2 .env.production .gitignore",
        "grep -m 1 .env.production .gitignore",
        "sed -i 's/x/y/' .env.production",
        "sed -i.bak 's/x/y/' .env.production",
        "sort -o /tmp/x .env.production",
        "sort -C .env.production",
        "diff -q .env.production .env.example",
        "cat .env.production | sha256sum",
        "cat *.md",
        "grep -r URL src",
        "grep -rn TODO .",
        "rg TODO",
        "echo \"$(date)\"; x=$(cat .env.production)",
        "URL=$(grep URL .env.production | cut -d= -f2-) echo done",
        "source .env.production; echo done",
        "set -x; set +x; source .env.production",
        "ENV_FILE=.env.production; echo \"using $ENV_FILE\"",
        "dotenv -e .env.production -- vite build --mode env",
        "cat config/environments/production.rb",
        "cat environments/production/main.tf",
        "true && cat .env.production > /tmp/x",
        "cd scripts && cat ../.env.production > /tmp/x",
        ">/dev/null cat .env.production",
        "cat .env.production 2>/tmp/x >&2",
        "bash -c 'cat .env.production' | wc -l",
        "bash -c 'cat .env.production' > /tmp/x",
        "uniq .env.production /tmp/out",
        "xxd .env.production /tmp/out",
        "jq -e .env.production app.json",
        "jq --arg p .env.production '.a' app.json",
        "jq -n --arg p .env.production '$p'",
        "jq -n '$ARGS' --args .env.production",
    ];
    judge(&root, &quiet, None)?;
    // A file of values that the base holds is public, by whatever path it is named.
    support::write(&root, "deploy/.env.production", "URL=public\n")?;
    git(&root, &["add", "-f", "deploy/.env.production"])?;
    git(&root, &["commit", "-q", "-m", "public"])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    let full = root.join("deploy/.env.production");
    let full = format!("cat {}", full.to_str().ok_or("path")?);
    // Through a linked folder too.
    std::fs::create_dir_all(root.join("deploy/sub"))?;
    std::os::unix::fs::symlink(root.join("deploy/sub"), root.join("sl"))?;
    let public = [
        "cat deploy/.env.production",
        "cat ./deploy/.env.production",
        "cat scripts/../deploy/.env.production",
        "cat sl/../.env.production",
        &full,
    ];
    judge(&root, &public, None)?;
    // Git is asked in the file's own folder, also from outside the project.
    let outside = format!("cd / && {full}");
    judge(&root, &[&outside], None)?;
    // A link into another repository that commits the file is no public file here.
    let other = project_files("live-public-other")?;
    support::write(&other, "prod.env", "URL=secret\n")?;
    git(&other, &["add", "-f", "prod.env"])?;
    git(&other, &["commit", "-q", "-m", "values"])?;
    git(
        &other,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    let _ = std::fs::remove_file(root.join(".env.production"));
    std::os::unix::fs::symlink(other.join("prod.env"), root.join(".env.production"))?;
    let linked = reason("cat .env.production", &root)?.unwrap_or_default();
    assert!(linked.contains(PRINTS), "{linked}");
    // So is a linked folder into it.
    std::os::unix::fs::symlink(&other, root.join("ext"))?;
    let folder = reason("cat ext/prod.env", &root)?.unwrap_or_default();
    assert!(folder.contains(PRINTS), "{folder}");
    // So is that repository's file by its full path: only this project's commits count.
    let full = other.join("prod.env");
    let full = full.to_str().ok_or("the folder name is not text")?;
    let full = reason(&format!("cat {full}"), &root)?.unwrap_or_default();
    assert!(full.contains(PRINTS), "{full}");
    Ok(())
}

#[test]
fn a_script_that_loads_production_values_by_itself_is_judged_as_a_run_with_them() -> Tested {
    let root = project("live-loads")?;
    let loads = "from dotenv import load_dotenv\nload_dotenv('.env.production')\n";
    let mut name = root.file_name().ok_or("name")?.to_owned();
    name.push("-copy.py");
    let outside = root.with_file_name(name);
    std::fs::write(&outside, loads)?;
    let outside = outside.to_str().ok_or("path")?;
    judge(
        &root,
        &[&format!("python3 {outside}")],
        Some("outside the repository"),
    )?;
    let node = "require('dotenv').config({ path: '.env.production' });\n";
    for (file, text) in [
        ("local/copy.py", loads),
        ("local/own.js", node),
        ("local/own.mjs", node),
        (
            "local/run.sh",
            "set -a; . ./.env.production; set +a\nnode scripts/fix.ts\n",
        ),
        (
            "local/tool",
            "#!/usr/bin/env node\nrequire('dotenv').config({ path: '.env.production' });\n",
        ),
        (
            "local/exports.sh",
            "export $(grep -v '^#' .env.production | xargs)\n",
        ),
        (
            "local/real/b.py",
            "from dotenv import load_dotenv\nload_dotenv('.env.production.local')\n",
        ),
        ("local/real/.env.production.local", "URL=x\n"),
        (
            "local/inline.sh",
            "python3 -c \"from dotenv import load_dotenv; load_dotenv('.env.production')\"\n",
        ),
        (
            "local/tool-1.2",
            "#!/usr/bin/env node\nrequire('dotenv').config({ path: '.env.production' });\n",
        ),
        (
            "local/versioned",
            "#!/usr/bin/python3.11\nfrom dotenv import load_dotenv\nload_dotenv('.env.production')\n",
        ),
        (
            "local/deep/beside.js",
            "require('dotenv').config({ path: require('path').resolve(__dirname, '../../.env.production') });\n",
        ),
        ("local/setup.cjs", node),
        (
            "local/own.ts",
            "import dotenv from 'dotenv';\ndotenv.config({ path: '.env.production' });\n",
        ),
        (
            "local/uv-tool",
            "#!/usr/bin/env -S uv run --script\nfrom dotenv import load_dotenv\nload_dotenv('.env.production')\n",
        ),
        (
            "local/beside.sh",
            "DIR=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\n. \"$DIR/../.env.production\"\n",
        ),
        // Node finds a path with no ending by its ending.
        (
            "local/found.js",
            "require('dotenv').config({ path: '.env.production' });\n",
        ),
        // Node takes rd/index.js before rd.ts, and a folder's main before index.js.
        ("local/rd/index.js", node),
        // bun takes bt.ts before the folder.
        ("local/bt.ts", node),
        ("local/bt/index.js", "console.log(1);\n"),
        // Node skips the first line and runs the code.
        (
            "local/both.js",
            "#!/usr/bin/env -S node --env-file=.env.production.local\nrequire('dotenv').config({ path: '.env.production' });\n",
        ),
        ("local/rd.ts", "export const a = 1;\n"),
        ("local/pk/package.json", "{\"main\": \"main.js\"}"),
        ("local/pk/main.js", node),
        (
            "local/pkg/index.js",
            "require('dotenv').config({ path: require('path').resolve(__dirname, '../../.env.production') });\n",
        ),
        (
            "local/deno-tool",
            "#!/usr/bin/env -S deno run --allow-run=/bin/bash\nDeno.readTextFileSync('.env.production');\n",
        ),
        // The interpreter of the first line is given the file.
        (
            "local/env-file",
            "#!/usr/bin/env -S node --env-file=.env.production\nconsole.log(1);\n",
        ),
        (
            "local/nested.sh",
            "sh -c '. ./.env.production; node scripts/fix.js'\n",
        ),
        (
            "local/tsx-tool",
            "#!/usr/bin/env -S npx tsx\nimport dotenv from 'dotenv';\ndotenv.config({ path: '.env.production' });\n",
        ),
        (
            "local/layered.js",
            "require('dotenv').config({ path: '.env.production' });\nrequire('dotenv').config({ path: '.env.production.local', override: true });\n",
        ),
        (
            "local/interp.js",
            "require('dotenv').config({ path: `${__dirname}/../.env.production` });\n",
        ),
        (
            "package.json",
            "{\"scripts\": {\"x\": \"node local/own.js\", \"y\": \"node local/interp.js\", \"two\": \"node local/own.js && node local/interp.js\", \"both\": \"node local/own.js && vercel deploy --prod\", \"peek\": \"node -e \\\"require('dotenv').config({ path: '.env.production' })\\\"\"}}",
        ),
    ] {
        support::write(&root, file, text)?;
    }
    let mut latin = b"# caf\xe9\n".to_vec();
    latin.extend_from_slice(loads.as_bytes());
    std::fs::write(root.join("local/latin.py"), latin)?;
    let mut zero = b"\0".to_vec();
    zero.extend_from_slice(loads.as_bytes());
    std::fs::write(root.join("local/zero.py"), zero)?;
    std::fs::create_dir_all(root.join("local/pp"))?;
    let fifo = hard_eng::work::tool_command(Path::new("mkfifo"), &root)
        .args(["local/pipe.py", "local/pp/package.json"])
        .status()?;
    assert!(fifo.success());
    git(&root, &["add", "package.json"])?;
    git(&root, &["commit", "-qm", "x"])?;
    git(
        &root,
        &["update-ref", "refs/remotes/origin/develop", "HEAD"],
    )?;
    let ignored = [
        "python3 local/copy.py",
        "node local/own.js",
        "bash local/run.sh",
        "source local/run.sh",
        ". local/run.sh",
        "node -r ./local/own.js scripts/fix.ts",
        "node --import ./local/own.mjs scripts/fix.ts",
        "npm run x",
        "./local/tool",
        "./local/tool-1.2",
        "bash local/inline.sh",
        "source local/exports.sh && node scripts/fix.ts",
        "./local/versioned",
        "node local/deep/beside.js",
        "NODE_OPTIONS='--require ./local/setup.cjs' node scripts/fix.ts",
        "NODE_OPTIONS='--require \"./local/setup.cjs\"' node scripts/fix.ts",
        "npx tsx local/own.ts",
        "./local/tsx-tool",
        "./local/uv-tool",
        "bash local/nested.sh",
        "bash local/beside.sh",
        "node local/found",
        "node local/pkg",
        "node local/rd",
        "node local/pk",
        "bun ./local/bt",
        "node local/both.js",
        "./local/deno-tool",
        "./local/env-file",
        "node local/layered.js",
        "python3 local/latin.py",
        "node local/interp.js",
    ];
    judge(&root, &ignored, Some("Git ignores"))?;
    // Each file the path can name is told.
    let both = reason("bun ./local/bt", &root)?.unwrap_or_default();
    assert!(
        both.contains("bt.ts") && both.contains("bt/index.js"),
        "{both}"
    );
    // Each script that loads them is told at once.
    let two = reason("node -r ./local/own.js local/interp.js", &root)?.unwrap_or_default();
    assert!(two.contains("own.js") && two.contains("interp.js"), "{two}");
    let both = reason("npm run both", &root)?.unwrap_or_default();
    assert!(both.contains("own.js") && both.contains("`both`"), "{both}");
    for both in ["npm run x && npm run y", "npm run two"] {
        let two = reason(both, &root)?.unwrap_or_default();
        assert!(two.contains("own.js") && two.contains("interp.js"), "{two}");
    }
    std::os::unix::fs::symlink(root.join("local/deep"), root.join("sl"))?;
    // The shell goes into a folder by its words, so `cd sl/..` is the top again.
    judge(
        &root,
        &["cd sl/.. && ./local/tool"],
        Some("production values"),
    )?;
    std::fs::remove_file(root.join("sl"))?;
    // The folder beside a script is where a link in its path leads.
    std::fs::create_dir_all(root.join("local/real/sub"))?;
    std::os::unix::fs::symlink(root.join("local/real/sub"), root.join("local/lk"))?;
    judge(&root, &["python3 local/lk/../b.py"], Some("Git ignores"))?;
    std::fs::remove_file(root.join("local/lk"))?;
    let inline = [
        "python3 -c \"from dotenv import load_dotenv; load_dotenv('.env.production')\"",
        "python3 -Sc \"from dotenv import load_dotenv; load_dotenv('.env.production')\"",
        "node -e \"require('dotenv').config({ path: '.env.production' })\"",
        "node -pe \"require('dotenv').config({ path: '.env.production' })\"",
        "python3 <<'EOF'\nfrom dotenv import load_dotenv\nload_dotenv('.env.production')\nEOF",
        "echo \"require('dotenv').config({ path: '.env.production' })\" | node",
        "deno eval \"Deno.readTextFileSync('.env.production')\"",
        "deno eval -p \"Deno.readTextFileSync('.env.production')\"",
        "tsx --eval \"require('dotenv').config({ path: '.env.production' })\"",
        "echo \"require('dotenv').config({ path: '.env.production' })\" | tsx",
        "echo \"require('dotenv').config({ path: '.env.production' })\" | deno run -",
    ];
    judge(&root, &inline, Some("stands in the command"))?;
    for (file, text) in [
        ("local/other.py", "import os\nos.environ['PROD_URL']\n"),
        (
            "local/note.js",
            "// never load .env.production here\nrequire('dotenv').config({ path: '.env.local' });\n",
        ),
        (
            "local/names.sh",
            "cut -d= -f1 .env.production\ngit check-ignore -q .env.production && echo ok\n",
        ),
        (
            "local/example.py",
            "load_dotenv('.env.production.example')\n",
        ),
        // A folder in the path of the first line names no language.
        (
            "local/rb",
            "#!/opt/node/bin/ruby\n# require('dotenv').config({ path: '.env.production' })\n",
        ),
    ] {
        support::write(&root, file, text)?;
    }
    let passing = [
        "python3 local/other.py",
        "node local/note.js",
        "bash local/names.sh",
        "python3 local/example.py",
        "python3 -c \"print(1)\"",
        "python3 local/zero.py",
        "python3 local/pipe.py",
        "node local/pp",
        // Code among the script's own arguments is not the runner's.
        "python3 local/other.py -c \"print('.env.production')\"",
        "NODE_OPTIONS='--require ./local/setup.cjs' ls",
        "export NODE_OPTIONS='--require ./local/setup.cjs'; python3 -c \"print(1)\"",
        "npm run peek",
        "./local/rb",
    ];
    judge(&root, &passing, None)?;
    merge(&root, "scripts/load.py", loads)?;
    judge(&root, &["python3 scripts/load.py"], None)?;
    support::write(&root, "scripts/load.py", &format!("{loads}print(1)\n"))?;
    judge(&root, &["python3 scripts/load.py"], Some("not committed"))?;
    std::fs::remove_file(root.join(".env.production"))?;
    judge(
        &root,
        &[
            "python3 local/copy.py",
            "node -e \"require('dotenv').config({ path: '.env.production' })\"",
        ],
        None,
    )
}
