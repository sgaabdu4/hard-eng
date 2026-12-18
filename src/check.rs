use crate::git::{self, AddedLine, Change, GENERATED_DIR, TreeHasher};
use crate::graph::{self, Pick};
use crate::record::{Evidence, Kind, Outcome as Verdict, Record, Subject, Writer};
use crate::report::{self, Format, JsonPlaces, JsonSpec, JsonType, Location, Outcome};
use crate::tools::sha256_hex;
use crate::tsc;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SWITCH_OFFS: [&str; 10] = [
    "eslint-disable",
    "oxlint-disable",
    "oxfmt-ignore",
    "prettier-ignore",
    "biome-ignore",
    "@ts-ignore",
    "@ts-nocheck",
    "@ts-expect-error",
    ".only(",
    ".skip(",
];

const OXLINT_SETTINGS: &str = r#"{
  "categories": { "correctness": "error", "suspicious": "error" },
  "rules": {
    "no-var": "error",
    "typescript/no-explicit-any": "error",
    "typescript/ban-ts-comment": "error"
  }
}
"#;

const OXFMT_SETTINGS: &str = r#"{
  "useTabs": false,
  "tabWidth": 2,
  "printWidth": 100,
  "endOfLine": "lf",
  "insertFinalNewline": true
}
"#;

const INSTALL_STEPS: &str = "run hard-eng tools install, then bun install --frozen-lockfile";
const KEPT_ENV: [&str; 3] = ["PATH", "HOME", "TMPDIR"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckError(pub String);

impl fmt::Display for CheckError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

impl std::error::Error for CheckError {}

impl From<git::GitError> for CheckError {
    fn from(error: git::GitError) -> Self {
        CheckError(error.0)
    }
}

fn io(error: std::io::Error) -> CheckError {
    CheckError(format!("a file operation failed: {error}"))
}

pub struct Options {
    pub root: PathBuf,
    pub base: String,
    pub records: PathBuf,
    pub bun: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub passed: bool,
    pub lines: Vec<String>,
}

struct Context<'a> {
    root: PathBuf,
    base: String,
    tree: String,
    dir: PathBuf,
    bun: &'a Path,
    changes: Vec<Change>,
    lintable: Vec<String>,
    pick: Pick,
}

struct Job {
    name: &'static str,
    outcome: Outcome,
    skipped: bool,
    evidence: PathBuf,
    inputs: String,
}

struct Exec {
    code: Option<i32>,
    stdout: Vec<u8>,
}

pub fn run(options: &Options) -> Result<Summary, CheckError> {
    let root = options.root.canonicalize().map_err(io)?;
    let base = git::resolve(&root, &options.base)?;
    let changes = git::changes(&root, &base)?;
    if changes.is_empty() {
        return Ok(Summary {
            passed: true,
            lines: vec!["hard-eng check: pass, no file changed".into()],
        });
    }
    preflight(&root)?;
    let lintable: Vec<String> = changes
        .iter()
        .filter(|change| {
            !change.deleted && tsc::is_source(&change.path) && !has_modules_folder(&change.path)
        })
        .map(|change| change.path.clone())
        .collect();
    let paths: Vec<String> = changes.iter().map(|change| change.path.clone()).collect();
    let pick = pick_packages(&root, &base, &paths)?;

    let hasher = TreeHasher::new(&root);
    let tree = hasher.hash()?;
    let dir = options.records.join(&tree);
    fs::create_dir_all(&dir).map_err(io)?;
    let context = Context {
        root,
        base,
        tree,
        dir,
        bun: &options.bun,
        changes,
        lintable,
        pick,
    };

    let mut lines = Vec::new();
    let mut passed = true;
    let mut ran = 0;
    for run_job in [format_job, lint_job, switch_off_job, types_job] {
        let job = run_job(&context)?;
        if hasher.hash()? != context.tree {
            lines.push(format!(
                "{}: a file changed during the run, so no record was written",
                job.name
            ));
            lines.push("Next step: finish the edit, then run hard-eng check again.".to_owned());
            return Ok(Summary {
                passed: false,
                lines,
            });
        }
        write_record(&context, &job)?;
        ran += 1;
        if !job.skipped && job.outcome != Outcome::Pass {
            passed = false;
            lines.extend(describe(&job));
        }
    }
    if passed {
        lines = vec![format!(
            "hard-eng check: pass ({ran} jobs, {} changed files, {} packages). Records: {}",
            context.changes.len(),
            context.pick.packages().len(),
            context.dir.display()
        )];
    } else {
        lines.push(format!(
            "Next step: fix the findings above, then run hard-eng check again. Evidence is in {}.",
            context.dir.display()
        ));
    }
    Ok(Summary { passed, lines })
}

fn has_modules_folder(path: &str) -> bool {
    path.split('/').any(|part| part == "node_modules")
}

fn preflight(root: &Path) -> Result<(), CheckError> {
    for tool in ["oxfmt", "oxlint", "tsc"] {
        if !root.join("node_modules/.bin").join(tool).exists() {
            return Err(CheckError(format!(
                "{tool} is not installed in {}. Next step: {INSTALL_STEPS}.",
                root.display()
            )));
        }
    }
    Ok(())
}

struct TempFolder(PathBuf);

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pick_packages(root: &Path, base: &str, paths: &[String]) -> Result<Pick, CheckError> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let folder = TempFolder(
        std::env::temp_dir().join(format!("hard-eng-base-{}-{nanos}", std::process::id())),
    );
    fs::create_dir_all(&folder.0).map_err(io)?;
    git::write_base_manifests(root, base, &folder.0)?;
    Ok(graph::pick(&folder.0, root, &[], paths))
}

fn exec(context: &Context<'_>, tool: &str, args: &[OsString]) -> Result<Exec, CheckError> {
    let script = context.root.join("node_modules/.bin").join(tool);
    let mut command = Command::new(context.bun);
    command
        .arg("--no-install")
        .arg(&script)
        .args(args)
        .current_dir(&context.root)
        .env_clear();
    for name in KEPT_ENV {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let output = command
        .env("DO_NOT_TRACK", "1")
        .env("BUN_ENABLE_CRASH_REPORTING", "0")
        .env("NO_COLOR", "1")
        .output()
        .map_err(|error| {
            CheckError(format!(
                "bun cannot start: {error}. Next step: {INSTALL_STEPS}."
            ))
        })?;
    if !output.stderr.is_empty() {
        let name = format!("{tool}-{}.stderr.txt", unique());
        fs::write(context.dir.join(name), &output.stderr).map_err(io)?;
    }
    Ok(Exec {
        code: output.status.code(),
        stdout: output.stdout,
    })
}

fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos())
}

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn file_args(files: &[String]) -> Vec<OsString> {
    files.iter().map(OsString::from).collect()
}

fn tool_version(root: &Path, package: &str) -> String {
    fs::read_to_string(root.join("node_modules").join(package).join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| {
            value
                .get("version")
                .and_then(|v| v.as_str().map(str::to_owned))
        })
        .unwrap_or_else(|| "unknown".into())
}

fn identity(context: &Context<'_>, job: &str, parts: &[String], files: &[String]) -> String {
    let mut text = format!(
        "hard-eng-check 1\njob {job}\nprogram {}\n",
        env!("CARGO_PKG_VERSION")
    );
    for part in parts {
        text.push_str(&format!("part {}\n", sha256_hex(part.as_bytes())));
    }
    for file in files {
        let digest = fs::read(context.root.join(file))
            .map_or_else(|_| "missing".to_owned(), |bytes| sha256_hex(&bytes));
        text.push_str(&format!("file {file} {digest}\n"));
    }
    sha256_hex(text.as_bytes())
}

fn skipped(context: &Context<'_>, name: &'static str, why: &str) -> Result<Job, CheckError> {
    let evidence = context.dir.join(format!("{name}.txt"));
    fs::write(&evidence, format!("{why}\n")).map_err(io)?;
    Ok(Job {
        name,
        outcome: Outcome::Pass,
        skipped: true,
        evidence,
        inputs: identity(context, name, &[why.to_owned()], &[]),
    })
}

fn format_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = "js-format";
    if context.lintable.is_empty() {
        return skipped(context, NAME, "no changed JavaScript or TypeScript file");
    }
    let settings = context.dir.join("js-format.settings.json");
    fs::write(&settings, OXFMT_SETTINGS).map_err(io)?;
    let mut args = os(&[
        "--check",
        "--disable-nested-config",
        "--no-ignore=cli,config",
        "-c",
    ]);
    args.push(settings.clone().into_os_string());
    args.extend(file_args(&context.lintable));
    let run = exec(context, "oxfmt", &args)?;
    let evidence = context.dir.join("js-format.txt");
    fs::write(&evidence, &run.stdout).map_err(io)?;
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::Oxfmt, run.code, &evidence),
        skipped: false,
        inputs: identity(
            context,
            NAME,
            &[
                OXFMT_SETTINGS.to_owned(),
                tool_version(&context.root, "oxfmt"),
            ],
            &context.lintable,
        ),
        evidence,
    })
}

fn lint_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = "js-lint";
    if context.lintable.is_empty() {
        return skipped(context, NAME, "no changed JavaScript or TypeScript file");
    }
    let settings = context.dir.join("js-lint.settings.json");
    fs::write(&settings, OXLINT_SETTINGS).map_err(io)?;
    let mut args = os(&[
        "--disable-nested-config",
        "--no-ignore=cli,config",
        "-f",
        "sarif",
        "-c",
    ]);
    args.push(settings.clone().into_os_string());
    args.extend(file_args(&context.lintable));
    let run = exec(context, "oxlint", &args)?;
    let evidence = context.dir.join("js-lint.sarif");
    fs::write(&evidence, &run.stdout).map_err(io)?;
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::Sarif, run.code, &evidence),
        skipped: false,
        inputs: identity(
            context,
            NAME,
            &[
                OXLINT_SETTINGS.to_owned(),
                tool_version(&context.root, "oxlint"),
            ],
            &context.lintable,
        ),
        evidence,
    })
}

fn switch_off_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = "switch-offs-added";
    let added: Vec<AddedLine> = git::added_lines(&context.root, &context.base, &context.changes)?
        .into_iter()
        .filter(|line| tsc::is_source(&line.path) && !has_modules_folder(&line.path))
        .collect();
    let findings: Vec<serde_json::Value> = added
        .iter()
        .filter(|line| {
            SWITCH_OFFS
                .iter()
                .any(|pattern| line.text.contains(pattern))
        })
        .map(|line| {
            serde_json::json!({
                "file": line.path,
                "line": line.line,
                "rule": "switch-off",
                "text": line.text.trim(),
            })
        })
        .collect();
    let evidence = context.dir.join("switch-offs-added.json");
    let body = serde_json::json!({ "scanned": added.len(), "findings": findings });
    fs::write(&evidence, body.to_string()).map_err(io)?;
    let spec = Format::Json(JsonSpec {
        required: vec![("scanned".into(), JsonType::Number)],
        findings: "findings".into(),
        places: Some(JsonPlaces {
            file: "file".into(),
            line: "line".into(),
            rule: Some("rule".into()),
        }),
    });
    let texts: Vec<String> = added
        .iter()
        .map(|line| format!("{}:{}:{}", line.path, line.line, line.text))
        .collect();
    Ok(Job {
        name: NAME,
        outcome: report::read(&spec, Some(0), &evidence),
        skipped: false,
        inputs: identity(context, NAME, &texts, &[]),
        evidence,
    })
}

fn slug(package: &str) -> String {
    package.replace('/', "__")
}

fn write_tsconfig(context: &Context<'_>, package: &str) -> Result<PathBuf, CheckError> {
    let folder = context.root.join(GENERATED_DIR);
    fs::create_dir_all(&folder).map_err(io)?;
    let path = folder.join(format!("{}.tsconfig.json", slug(package)));
    let body = serde_json::json!({
        "extends": format!("../../../{package}/tsconfig.json"),
        "compilerOptions": { "noEmit": true }
    });
    fs::write(&path, body.to_string()).map_err(io)?;
    Ok(path)
}

fn refusal(file: String, why: String) -> Location {
    Location {
        file,
        line: None,
        rule: Some(why),
    }
}

fn types_job(context: &Context<'_>) -> Result<Job, CheckError> {
    const NAME: &str = "js-types";
    let packages: Vec<String> = match &context.pick {
        Pick::Some { entries } => entries.keys().cloned().collect(),
        Pick::All { known, .. } => known.iter().cloned().collect(),
    };
    let evidence = context.dir.join("js-types.txt");
    let version = tool_version(&context.root, "typescript");
    let default_strict = tsc::major(&version).is_some_and(|major| major >= 6);
    let mut identity_files = Vec::new();
    let mut refusals: Vec<Location> = Vec::new();
    let mut configs = Vec::new();

    if packages.is_empty() {
        refusals.push(refusal(
            "package.json".into(),
            "no package was found, so the program cannot choose what to type check".into(),
        ));
    }
    for package in &packages {
        let project = format!("{package}/tsconfig.json");
        if !context.root.join(&project).is_file() {
            refusals.push(refusal(
                project,
                "this package has no tsconfig.json, so it cannot be type checked".into(),
            ));
            continue;
        }
        identity_files.push(project.clone());
        let generated = write_tsconfig(context, package)?;
        let settings = exec(
            context,
            "tsc",
            &[
                OsString::from("-p"),
                generated.clone().into_os_string(),
                OsString::from("--showConfig"),
            ],
        )?;
        let shown = String::from_utf8_lossy(&settings.stdout).into_owned();
        if settings.code != Some(0) {
            refusals.push(refusal(
                project,
                "the compiler cannot read the effective settings".into(),
            ));
            continue;
        }
        let problems = tsc::judge(&shown, default_strict);
        let had_problems = !problems.is_empty();
        refusals.extend(
            problems
                .into_iter()
                .map(|why| refusal(project.clone(), why)),
        );
        if had_problems {
            continue;
        }
        let listing = exec(
            context,
            "tsc",
            &[
                OsString::from("-p"),
                generated.clone().into_os_string(),
                OsString::from("--listFilesOnly"),
            ],
        )?;
        let sources: Vec<String> = git::tree_files(&context.root, package)?
            .into_iter()
            .filter(|file| tsc::is_source(file) && !has_modules_folder(file))
            .collect();
        let listed = String::from_utf8_lossy(&listing.stdout).into_owned();
        let missing = tsc::left_out(&context.root, &listed, &sources);
        let none_listed = listing.code != Some(0);
        if none_listed {
            refusals.push(refusal(
                project.clone(),
                "the compiler cannot list the compiled files".into(),
            ));
        }
        refusals.extend(
            missing
                .into_iter()
                .map(|file| refusal(file, "this source file is not in the compiled set".into())),
        );
        configs.push(generated);
    }

    if !refusals.is_empty() {
        let text: String = refusals
            .iter()
            .map(|place| format!("{} {}\n", place.file, place.rule.as_deref().unwrap_or("")))
            .collect();
        fs::write(&evidence, text).map_err(io)?;
        return Ok(Job {
            name: NAME,
            outcome: Outcome::Findings {
                count: refusals.len(),
                locations: refusals,
            },
            skipped: false,
            inputs: identity(context, NAME, &[version], &identity_files),
            evidence,
        });
    }

    let mut combined = Vec::new();
    let mut code = Some(0);
    for generated in &configs {
        let run = exec(
            context,
            "tsc",
            &[
                OsString::from("-p"),
                generated.clone().into_os_string(),
                OsString::from("--pretty"),
                OsString::from("false"),
                OsString::from("--extendedDiagnostics"),
            ],
        )?;
        combined.extend_from_slice(&run.stdout);
        if code == Some(0) {
            code = run.code;
        }
    }
    fs::write(&evidence, &combined).map_err(io)?;
    let mut inputs = context
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect::<Vec<_>>();
    inputs.retain(|path| {
        !context
            .changes
            .iter()
            .any(|change| change.path == *path && change.deleted)
    });
    inputs.extend(identity_files);
    Ok(Job {
        name: NAME,
        outcome: report::read(&Format::Tsc, code, &evidence),
        skipped: false,
        inputs: identity(context, NAME, &[version], &inputs),
        evidence,
    })
}

fn write_record(context: &Context<'_>, job: &Job) -> Result<(), CheckError> {
    let result = match (&job.outcome, job.skipped) {
        (_, true) => Verdict::Skipped,
        (Outcome::Pass, false) => Verdict::Success,
        _ => Verdict::Failure,
    };
    let mut paths: Vec<String> = context
        .changes
        .iter()
        .map(|change| change.path.clone())
        .collect();
    paths.sort();
    let record = Record {
        kind: Kind::CheckJob {
            job: job.name.to_owned(),
        },
        writer: Writer::DeveloperMachine {},
        subject: Subject {
            tree: context.tree.clone(),
            base: context.base.clone(),
            paths,
        },
        inputs: job.inputs.clone(),
        result,
        evidence: Evidence::ToolReport {
            path: job.evidence.display().to_string(),
        },
    };
    let text = record
        .to_json()
        .map_err(|error| CheckError(format!("a record cannot be written: {error}")))?;
    fs::write(context.dir.join(format!("{}.json", job.name)), text).map_err(io)
}

fn describe(job: &Job) -> Vec<String> {
    match &job.outcome {
        Outcome::Pass => Vec::new(),
        Outcome::Invalid(reason) => vec![format!(
            "{}: the result cannot be trusted: {reason}",
            job.name
        )],
        Outcome::Findings { count, locations } => {
            let mut lines: Vec<String> = locations
                .iter()
                .map(|place| {
                    let at = match place.line {
                        Some(line) => format!("{}:{line}", place.file),
                        None => place.file.clone(),
                    };
                    match &place.rule {
                        Some(rule) => format!("{at} {rule} ({})", job.name),
                        None => format!("{at} ({})", job.name),
                    }
                })
                .collect();
            if *count > locations.len() {
                lines.push(format!(
                    "{}: {} more findings with no place, see {}",
                    job.name,
                    count - locations.len(),
                    job.evidence.display()
                ));
            }
            lines
        }
    }
}
