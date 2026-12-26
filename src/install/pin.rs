use super::{
    Existing, InstallError, Target, changed_by, failed, hosted_dart, read, refuse_no_folder,
};
use crate::git::{self, GitError, shell_word, shown};
use crate::jobs::WORKFLOW;
use crate::pin::{Builds, builds};
use crate::project::{self, Project};
use crate::tools::{platform, sha256_hex};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode};

const FOLDER: &str = ".he";
pub(crate) const LOCK: &str = ".he/hard-eng.lock";
pub(crate) const PROGRAM: &str = ".he/hard-eng";
const FETCH: &str = ".he/fetch.sh";
/// The lock file and what install writes beside it. The settings are left out, because people change them.
pub(crate) const FILES: [&str; 4] = [LOCK, PROGRAM, FETCH, WORKFLOW];
/// The ones that install makes. The lock file is chosen by a person, so it is read in a review.
pub(crate) const MADE: [&str; 3] = [PROGRAM, FETCH, WORKFLOW];
const LAUNCH_TEXT: &str = include_str!("../../release/launch.sh");
const FETCH_TEXT: &str = include_str!("../../release/fetch.sh");
/// Each mark stands where YAML allows it, so the checks of this repository can read the file.
const WORKFLOW_TEXT: &str = include_str!("../../text/ci.yml");
/// The jobs of a project with iPhone or Mac code.
const APPLE_TEXT: &str = include_str!("../../text/apple.yml");
const APPLE_ENV: &str = "
      BASE_SHA: ${{ github.event.pull_request.base.sha || github.event.before }}
      HARD_ENG_APPLE: ${{ needs.apple.result }}";
const PACKAGES: &str = r#"      - name: Install the project's locked packages without lifecycle scripts
        run: '"$(.he/hard-eng tools path bun)" install --frozen-lockfile --ignore-scripts'
"#;
/// Each job asks, because the jobs share one cache of the tools and the first to end fills it.
/// A Chrome of the machine comes first: on GitHub's machines AppArmor gives the pinned one no sandbox.
const BROWSER: &str = "      - name: Install the pinned browser where the machine has none
        shell: bash
        run: command -v google-chrome google-chrome-stable chromium chromium-browser || .he/hard-eng tools install chrome-headless-shell
";
/// The job `screens` also opens the changed pages of an app in this engine.
const SAFARI: &str = "      - name: Install the pinned engine of Safari
        run: .he/hard-eng tools install webkit
        if: runner.arch == 'X64'";
/// A hosted machine lacks some of the engine's packages. One of your own holds them in its image, because a job there may have no right to install any.
const SAFARI_PACKAGES: &str = "      - name: Install the system packages of that engine
        if: github.job == 'verify' && runner.arch == 'X64' && runner.environment == 'github-hosted'
        shell: bash
        run: sudo bash \"$(dirname \"$(.he/hard-eng tools path webkit)\")/../install-dependencies.sh\" --autoinstall
";
const SAFARI_STORED: &str =
    " && (steps.tools.outputs.cache-hit != 'true' || steps.machine.outputs.tools != '')";
const STORED: &str =
    "        if: steps.tools.outputs.cache-hit != 'true' || steps.machine.outputs.tools != ''
";
const SCRIPTS: &str = r#"      - name: Run the build and the browser tests of the project
        env:
          COMMAND: ${{ github.job }}
@VARIABLES@        run: test "$COMMAND" != check || .he/hard-eng scripts --base "$BASE_SHA"
"#;
/// The commands of `prepare` stand in later steps and may call uv too.
const UV: [&str; 3] = [
    ".he/hard-eng tools install uv",
    r#"uv="$(.he/hard-eng tools path uv)""#,
    r#"PATH="${uv%/*}:$PATH"; echo "${uv%/*}" >> "$GITHUB_PATH""#,
];
const BUN_ON_PATH: &str = r#"PATH="$(dirname "$(.he/hard-eng tools path bun)"):$PATH""#;
const HOSTED: &str = "linux-x64";
const GITLAB: &str = ".gitlab-ci.yml";

/// These commands are about the pin itself, or run in no project.
const FREE: [&str; 7] = [
    "--version",
    "help",
    "--help",
    "-h",
    "install",
    "pin",
    "versions",
];

/// Gives the command to the program that the lock file of the project names, when another one was started.
/// `None` where this program is the right one.
pub(crate) fn start_pinned(words: &[&str]) -> Option<ExitCode> {
    if words.first().is_none_or(|word| FREE.contains(word)) {
        return None;
    }
    let named = words
        .windows(2)
        .find(|pair| pair.first() == Some(&"--root"));
    let root = Path::new(named.and_then(|pair| pair.get(1)).unwrap_or(&"."));
    // With no launcher the project is not set up yet, and nothing could fetch the other program.
    fs::symlink_metadata(root.join(PROGRAM)).ok()?;
    let lock = fs::read_to_string(root.join(LOCK)).ok()?;
    let builds = builds(&lock).ok()?;
    let pinned = builds.get(platform()?)?.program.as_str();
    let own = std::env::current_exe().ok()?;
    let is_in = |folder: &Path| folder.file_name().is_some_and(|name| name == pinned);
    if own.parent().is_some_and(is_in) || sha256_hex(&fs::read(&own).ok()?) == pinned {
        return None;
    }
    let data = crate::tools::data_dir_from_env().ok()?;
    let program = data.join("programs").join(pinned).join("hard-eng");
    let is_whole = |found: &fs::Metadata| found.is_file() && found.len() > 0;
    let mut why = "it is not on this machine yet".to_owned();
    if fs::metadata(&program).is_ok_and(|found| is_whole(&found)) {
        why = Command::new(&program).args(words).exec().to_string();
    }
    let asked: Vec<String> = words
        .iter()
        .map(|word| shell_word(Path::new(word)))
        .collect();
    eprintln!(
        "hard-eng: {LOCK} names another version of the program than this one, and that one does not start: {why}. Next step: run `{} {}`, which fetches it.",
        crate::start::program(root),
        asked.join(" ")
    );
    Some(ExitCode::FAILURE)
}

/// What a project with a lock file gets beside the files of each project.
pub(super) struct Pin {
    pub files: Vec<Target>,
    /// What install left out, with the next step.
    pub open: Option<String>,
}

/// `None` where the project holds no lock file, so its program comes from the PATH.
pub(super) fn plan(root: &Path) -> Result<Option<Pin>, InstallError> {
    refuse_no_folder(root, FOLDER)?;
    let Some(lock) = read(&root.join(LOCK), LOCK)? else {
        return Ok(None);
    };
    if let Some(name) = ignored(root, &[LOCK, PROGRAM, FETCH])? {
        return Err(InstallError::new(
            format!("{}.", why_ignored(name)),
            step_for_ignored(name),
        ));
    }
    let builds = builds(&lock.text).map_err(|why| {
        InstallError::new(
            format!("{LOCK} is not a lock file of Hard Eng: {why}."),
            format!("take {LOCK} again from the release that you want"),
        )
    })?;
    is_this_program(&builds)?;
    let mut files = vec![
        own_file(root, FETCH, FETCH_TEXT, 0o644)?,
        own_file(root, PROGRAM, LAUNCH_TEXT, 0o755)?,
    ];
    let (more, why) = workflow(root, &builds)?;
    files.extend(more);
    let open = why.map(|why| format!("{WORKFLOW} is not written: {why}"));
    // Install itself sets the bit on the disk.
    let is_own = git::repository(root).is_err() || git::reads_modes(root).map_err(failed)?;
    let mode = if is_own {
        None
    } else {
        without_execute_bit(root).map_err(failed)?
    };
    let open = match (open, mode) {
        (Some(open), Some(mode)) => Some(format!("{open}.\n{mode}")),
        (open, mode) => open.or(mode),
    };
    Ok(Some(Pin { files, open }))
}

/// Why other clones cannot start the launcher. Where Git reads the mode from the disk, a commit
/// takes the one there. Else it keeps the one that it holds, and a new file gets none.
pub(crate) fn without_execute_bit(root: &Path) -> Result<Option<String>, GitError> {
    if git::repository(root).is_err() {
        return Ok(None);
    }
    let (has_bit, step) = if git::reads_modes(root)? {
        let mode = fs::metadata(root.join(PROGRAM)).map(|found| found.permissions().mode());
        (
            mode.is_ok_and(|mode| mode & 0o100 != 0),
            format!("chmod +x {PROGRAM}"),
        )
    } else {
        let mode = git::index_mode(root, PROGRAM)?;
        (
            mode.as_deref() == Some("100755"),
            format!("git add --chmod=+x {PROGRAM}"),
        )
    };
    Ok((!has_bit).then(|| {
        format!("Git gets {PROGRAM} without its execute bit, so no other clone can start it. Next step: {step}, then commit it")
    }))
}

/// The files that the workflow is written from, so a change of one of them can leave it old.
pub(crate) fn is_input(path: &str) -> bool {
    const TOP_ONLY: [&str; 5] = [
        project::FILE,
        "package.json",
        ".fvmrc",
        ".fvm/fvm_config.json",
        ".tool-versions",
    ];
    const IN_EACH_FOLDER: [&str; 7] = [
        "pubspec.yaml",
        "pubspec.lock",
        "pubspec_overrides.yaml",
        "pyproject.toml",
        "requirements.txt",
        "uv.lock",
        "poetry.lock",
    ];
    let name = path.rsplit('/').next().unwrap_or(path);
    TOP_ONLY.contains(&path) || IN_EACH_FOLDER.contains(&name)
}

/// Whether a project with a lock file holds a workflow that install wrote.
pub(crate) fn has_workflow(root: &Path) -> bool {
    root.join(LOCK).is_file()
        && fs::read_to_string(root.join(WORKFLOW)).is_ok_and(|text| text.starts_with(STAMP))
}

/// Why install cannot write the SDK steps of the workflow any more.
pub(crate) fn unwritable(root: &Path) -> Option<String> {
    let project = Project::optional(root).ok()?;
    let place = root.canonicalize().ok()?;
    hosted_dart::steps(&place, project.as_ref()).ok()?.err()
}

/// Each file of the pin that is not as install writes it, with the reason.
pub(crate) fn strange(root: &Path) -> Vec<(String, String)> {
    let text = |name: &str| fs::read_to_string(root.join(name)).ok();
    let is_edited = || {
        text(WORKFLOW).is_some_and(|text| {
            let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
            first.starts_with(STAMP) && first.trim_end() != stamp(rest)
        })
    };
    let one = |name: &str, why: &str| (name.to_owned(), why.to_owned());
    match plan(root) {
        Ok(Some(pin)) => {
            let is_other = |file: &&Target| {
                let new = file.new.as_ref().map(|(new, _)| new);
                new.is_some_and(|new| Some(new) != file.old.as_ref().map(|old| &old.text))
            };
            let files = pin.files.iter().filter(is_other);
            let files = files.filter(|file| FILES.contains(&file.name.as_str()));
            let mut found: Vec<_> = files
                .map(|file| match file.old {
                    Some(_) => one(&file.name, "its text is another one"),
                    None => one(&file.name, "it is not there"),
                })
                .collect();
            if pin.open.is_some() && is_edited() {
                found.push(one(WORKFLOW, "it was changed after install wrote it"));
            }
            found
        }
        Ok(None) => {
            let is_left = [PROGRAM, FETCH]
                .into_iter()
                .any(|name| text(name).is_some())
                || text(WORKFLOW).is_some_and(|text| text.starts_with(STAMP));
            let gone = one(LOCK, "it is not there, and the files that need it are");
            is_left.then_some(gone).into_iter().collect()
        }
        Err(error) => {
            let named = FILES.into_iter().filter(|name| error.reason.contains(name));
            let first = named.min_by_key(|name| error.reason.find(name));
            vec![one(first.unwrap_or(LOCK), &error.to_string())]
        }
    }
}

/// The text of each file that install makes for the lock file of the project, or none when that names another program.
pub(crate) fn made(root: &Path) -> BTreeMap<String, String> {
    let files = plan(root).ok().flatten().map(|pin| pin.files);
    // A file that is right already owes no new text.
    let new = |file: Target| {
        let text = file.new.map(|(text, _)| text);
        Some((file.name, text.or(file.old.map(|old| old.text))?))
    };
    files
        .unwrap_or_default()
        .into_iter()
        .filter_map(new)
        .collect()
}

/// The first of these files that Git ignores: it would stay in this clone alone.
fn ignored<'a>(root: &Path, names: &[&'a str]) -> Result<Option<&'a str>, InstallError> {
    let Ok(place) = root.canonicalize() else {
        return Ok(None);
    };
    let Ok(top) = git::repository(&place) else {
        return Ok(None);
    };
    for name in names {
        if git::is_ignored(&top, &place.join(name)).map_err(failed)? {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// One line for each of these files that Git ignores and does not hold, so that no plain commit takes it.
pub(super) fn never_committed(root: &Path, names: &[&str]) -> Result<Vec<String>, InstallError> {
    // A project folder that Git ignores as a whole is in no commit on purpose.
    if let Ok(place) = root.canonicalize()
        && let Ok(top) = git::repository(&place)
        && place != top
        && git::is_ignored(&top, &place).map_err(failed)?
    {
        return Ok(Vec::new());
    }
    let mut lines = Vec::new();
    for name in names {
        if ignored(root, &[name])?.is_some() {
            let (why, step) = (why_ignored(name), step_for_ignored(name));
            lines.push(format!("{why}. Next step: {step}"));
        }
    }
    Ok(lines)
}

fn why_ignored(name: &str) -> String {
    format!("Git ignores {name}, so no other clone would get it")
}

fn step_for_ignored(name: &str) -> String {
    format!("take out the line that `git check-ignore -v {name}` names")
}

fn is_this_program(builds: &Builds) -> Result<(), InstallError> {
    let again = || {
        format!(
            "run `sh {FETCH} {LOCK} <new file>` with the two files of the release, and start install with that file"
        )
    };
    let bytes = std::env::current_exe().and_then(fs::read).map_err(|why| {
        InstallError::new(
            format!("the running program cannot be read: {why}."),
            again(),
        )
    })?;
    let own = sha256_hex(&bytes);
    let pinned = platform().and_then(|name| builds.get(name));
    if pinned.is_some_and(|pinned| pinned.program == own) {
        return Ok(());
    }
    Err(InstallError::new(
        format!(
            "{LOCK} names another program than the one that runs now, so its files would not fit."
        ),
        again(),
    ))
}

/// A file that only install writes, so its text always becomes the text of this version.
fn own_file(root: &Path, name: &str, text: &str, mode: u32) -> Result<Target, InstallError> {
    let path = root.join(name);
    let old = read(&path, name)?;
    let is_right =
        |old: &Existing| old.text == text && old.permissions.mode() & 0o111 == mode & 0o111;
    let new = (!old.as_ref().is_some_and(is_right))
        .then(|| (text.to_owned(), Some(fs::Permissions::from_mode(mode))));
    Ok(Target {
        name: name.to_owned(),
        path,
        old,
        new,
    })
}

/// The files of the workflow with the settings that it needs, and why this project gets no workflow.
fn workflow(root: &Path, builds: &Builds) -> Result<(Vec<Target>, Option<String>), InstallError> {
    let none = |why: String| Ok((Vec::new(), Some(why)));
    let Ok(place) = root.canonicalize() else {
        return none("the project folder cannot be read".into());
    };
    if git::repository(&place).ok().as_deref() != Some(place.as_path()) {
        return none(
            "the project folder is not the top of its Git repository, and GitHub reads workflows only there".into(),
        );
    }
    if fs::symlink_metadata(root.join(GITLAB)).is_ok() {
        return none(format!(
            "this project runs its checks on GitLab, by {GITLAB}"
        ));
    }
    if !builds.contains_key(HOSTED) {
        return none(format!(
            "{LOCK} has no build for {HOSTED}, which the hosted machine needs"
        ));
    }
    let is_there = |name: &str| fs::symlink_metadata(root.join(name)).is_ok();
    if let Some(name) = ignored(root, &[WORKFLOW, project::FILE])? {
        return none(format!(
            "{}. Next step: {}, then run install again",
            why_ignored(name),
            step_for_ignored(name)
        ));
    }
    let named = Project::base_branch(root)
        .map_err(|why| InstallError::new(format!("{why}."), format!("repair {}", project::FILE)))?;
    let mut files = Vec::new();
    let base = match named {
        Some(base) => base,
        None => {
            let Some(base) = git::origin_default(root).map_err(failed)? else {
                return none(format!(
                    "the base branch is not known. Next step: name it in {}: {{\"schema_version\": 1, \"base_branch\": \"<branch>\"}}. Then run install again",
                    project::FILE
                ));
            };
            if !is_there(project::FILE) {
                files.push(own_file(root, project::FILE, &settings(&base), 0o644)?);
            }
            base
        }
    };
    let own = Project::optional(root)
        .map_err(|why| InstallError::new(format!("{why}."), format!("repair {}", project::FILE)))?;
    let dart = hosted_dart::steps(&place, own.as_ref())?;
    let (mut steps, mut on_mac) = match dart {
        Ok(steps) => (steps.linux, steps.mac),
        Err(why) => return Ok((files, Some(why))),
    };
    if is_there("package.json") {
        steps.push_str(PACKAGES);
        on_mac.push_str(PACKAGES);
    }
    let python = crate::languages::hosted_installs(root);
    if !python.is_empty() {
        let lines = UV.map(str::to_owned).into_iter().chain(python);
        steps.push_str(&step("Install the Python packages of the project", lines));
    }
    let has_screens = own.as_ref().is_some_and(Project::has_screened_app);
    // One step for each command, so that each starts in the top folder and none hides the failure of another.
    let (commands, variables) = own.map_or_else(Default::default, |project| {
        (project.prepare, project.prepare_variables)
    });
    for command in commands {
        let lines = [BUN_ON_PATH.to_owned(), command];
        let prepare = step_with("Prepare the project", &variables, lines.into_iter());
        steps.push_str(&prepare);
        on_mac.push_str(&prepare);
    }
    let scripts = if is_there("package.json") {
        SCRIPTS.replace("@VARIABLES@", &passed_on(&variables))
    } else {
        String::new()
    };
    let listed = git::tree_files(&place, ".").map_err(failed)?;
    let is_apple = crate::apple::has_code(&place, &listed.into_iter().collect());
    let steps = (steps.as_str(), is_apple.then_some(on_mac.as_str()));
    let workflow = hosted_text(&pushed_branches(root, &base)?, steps, &scripts, has_screens);
    files.push(owned_workflow(root, &workflow)?);
    Ok((files, None))
}

pub(super) fn settings(base: &str) -> String {
    settings_with(base, &[], &[])
}

/// `environments`: the names, when the project has its own list of them.
/// `delivery`: the commands of the older version that look at the live version after a merge.
pub(super) fn settings_with(
    base: &str,
    environments: &[String],
    delivery: &[serde_json::Value],
) -> String {
    let base = serde_json::Value::from(base);
    let names: Vec<String> = environments
        .iter()
        .map(|name| serde_json::Value::from(name.as_str()).to_string())
        .collect();
    let mut more = if names.is_empty() {
        String::new()
    } else {
        format!(",\n  \"environments\": [{}]", names.join(", "))
    };
    let steps: Vec<String> = delivery.iter().map(|step| format!("    {step}")).collect();
    if !steps.is_empty() {
        more += &format!(",\n  \"delivery\": [\n{}\n  ]", steps.join(",\n"));
    }
    format!("{{\n  \"schema_version\": 1,\n  \"base_branch\": {base}{more}\n}}\n")
}

/// One step of the workflow. A line that fails ends it.
pub(super) fn step(name: &str, lines: impl Iterator<Item = String>) -> String {
    step_with(name, &[], lines)
}

/// A step that gets these repository variables in its environment.
fn step_with(name: &str, variables: &[String], lines: impl Iterator<Item = String>) -> String {
    let lines = lines.map(|line| format!("          {line}\n"));
    let mut env = passed_on(variables);
    if !env.is_empty() {
        env.insert_str(0, "        env:\n");
    }
    format!(
        "      - name: {name}\n        shell: bash\n{env}        run: |\n{}",
        lines.collect::<String>()
    )
}

fn passed_on(variables: &[String]) -> String {
    variables
        .iter()
        .map(|name| format!("          {name}: ${{{{ vars.{name} }}}}\n"))
        .collect()
}

/// `on_mac`: the steps that prepare the project on a Mac, when it has code for one.
fn hosted_text(
    branches: &str,
    (steps, on_mac): (&str, Option<&str>),
    scripts: &str,
    has_screens: bool,
) -> String {
    let apple = on_mac.map(|steps| APPLE_TEXT.replace("@MAC_PACKAGES@", steps));
    // A workflow with a name that nothing uses is refused by the job `workflows`.
    let (needs, shared, env) = match &apple {
        Some(_) => ("[stage, apple]", "", APPLE_ENV),
        None => ("stage", " &env", " *env"),
    };
    // A cache from before the project had screens holds no browser, and one of an own machine holds a browser that a hosted one cannot start.
    // The job `tools` only names a store that is there, so it needs no browser then.
    let (browser, stored, key) = if has_screens {
        (
            [BROWSER, SAFARI, "\n", SAFARI_PACKAGES].concat(),
            [BROWSER, STORED, SAFARI, SAFARI_STORED, "\n"].concat(),
            "-screens-${{ runner.environment }}",
        )
    } else {
        (String::new(), String::new(), "")
    };
    WORKFLOW_TEXT
        .replace("@BROWSER_KEY@", key)
        .replace("      # @STORED_BROWSER@\n", &stored)
        .replace("      # @BROWSER@\n", &browser)
        .replace("  # @APPLE@", apple.as_deref().unwrap_or_default())
        .replace("\"@VERIFY_NEEDS@\"", needs)
        .replace(" # @SHARED_ENV@", shared)
        .replace(" \"@VERIFY_ENV@\"", env)
        .replace("[\"@BASE@\"]", branches)
        .replace("\"@BASE@\"", "${{ github.ref_name }}")
        .replace("      # @PACKAGES@\n", steps)
        .replace("      # @SCRIPTS@\n", scripts)
}

fn owned_workflow(root: &Path, body: &str) -> Result<Target, InstallError> {
    for folder in [".github", ".github/workflows"] {
        refuse_no_folder(root, folder)?;
    }
    let path = root.join(WORKFLOW);
    let old = read(&path, WORKFLOW)?;
    let first_line = stamp(body);
    let text = format!("{first_line}\n{body}");
    if let Some(old) = &old
        && is_changed(&old.text)
    {
        let error = InstallError::new(
            format!(
                "{WORKFLOW} is not the file that install wrote, or it was changed after that. The program trusts only a run of this file, so it holds the jobs of Hard Eng alone."
            ),
            format!(
                "name the commands that the project needs before the checks in `prepare` of {}, and move your own jobs to another file, such as with `git mv {WORKFLOW} {}`",
                project::FILE,
                shell_word(Path::new(".github/workflows/project.yml"))
            ),
        );
        return Err(changed_by::told(
            root,
            WORKFLOW,
            &old.text,
            &is_changed,
            error,
        ));
    }
    let new = old
        .as_ref()
        .is_none_or(|old| old.text.lines().next().map(str::trim_end) != Some(&first_line))
        .then(|| (text, old.as_ref().map(|old| old.permissions.clone())));
    Ok(Target {
        name: WORKFLOW.to_owned(),
        path,
        old,
        new,
    })
}

/// The branches whose pushes start the workflow: the one that work lands on, and the default branch, which releases go to.
fn pushed_branches(root: &Path, base: &str) -> Result<String, InstallError> {
    let default = git::origin_default(root).map_err(failed)?;
    let old = read(&root.join(WORKFLOW), WORKFLOW)?;
    let kept = || released(&old.as_ref()?.text, base);
    let mut branches = vec![base.to_owned()];
    branches.extend(default.filter(|branch| branch != base).or_else(kept));
    let branches = serde_json::Value::from(branches).to_string();
    Ok(branches.replace("\",\"", "\", \""))
}

/// The second branch of the push trigger that install wrote. A clone can know no default branch, or an old one.
fn released(workflow: &str, base: &str) -> Option<String> {
    let said: serde_json::Value = yaml_serde::from_str(workflow).ok()?;
    match said.pointer("/on/push/branches")?.as_array()?.as_slice() {
        [first, second] if first == base => second.as_str().map(str::to_owned),
        _ => None,
    }
}

/// Whether the workflow says another thing than its first line was written for.
fn is_changed(text: &str) -> bool {
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    first.trim_end() != stamp(rest)
}

const STAMP: &str = "# Written by `hard-eng install`, sha256:";

/// Whether install wrote the workflow of this project.
pub(crate) fn is_written(root: &Path) -> bool {
    fs::read_to_string(root.join(WORKFLOW)).is_ok_and(|text| text.starts_with(STAMP))
}

/// The first line, with a digest of what the YAML says, so a formatter may change blank lines, quotes, indents and comments.
fn stamp(body: &str) -> String {
    let value = yaml_serde::from_str::<serde_json::Value>(body);
    let said = value.map_or_else(|_| body.to_owned(), |value| value.to_string());
    let digest = sha256_hex(said.as_bytes());
    let digest = digest.get(..16).unwrap_or(&digest);
    format!("{STAMP}{digest}. Keep your own jobs in another file.")
}

/// The word that starts the pinned program from any folder of the project, with links and worktrees followed.
pub(super) fn from_top(root: &Path) -> Result<String, InstallError> {
    let below = root.canonicalize().ok().and_then(|root| {
        let top = git::repository(&root).ok()?;
        root.strip_prefix(top).ok().map(Path::to_owned)
    });
    let below = below.unwrap_or_default();
    let prefix = git::path_text(&below).map_err(failed)?;
    if prefix.contains(|c: char| c.is_control() || "\"$`\\".contains(c)) {
        return Err(InstallError::new(
            format!(
                "the path of the project folder, {}, holds a sign that a shell reads.",
                shown(&below)
            ),
            "rename that folder".into(),
        ));
    }
    let gap = if prefix.is_empty() { "" } else { "/" };
    Ok(format!("{prefix}{gap}{PROGRAM}"))
}
