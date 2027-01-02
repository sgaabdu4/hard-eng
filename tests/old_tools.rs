mod program_file;
mod scratch;

use hard_eng::tools::sha256_hex;
use std::error::Error;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

type Fine = Result<(), Box<dyn Error>>;

const LOCK: &str = ".he/hard-eng.lock";
const NEW: &str = "hard-eng-1.3.0-into-main";
const TOLD: &str = "chore: take out old tools nothing starts";
const ROOT: &str = include_str!("data/old_tools/package.json");
const WEB: &str = include_str!("data/old_tools/web.package.json");
const BEFORE: &str = include_str!("data/old_tools/bun-150/before.bun.lock");
const AFTER: &str = include_str!("data/old_tools/bun-150/after.bun.lock");
const BIOME: &str = "{\"linter\": {\"enabled\": true}}\n";
const TYPES: &str = "export const one = 1;\n";

fn lock(version: &str, text: &str) -> String {
    let digest = sha256_hex(text.as_bytes());
    let line = |name: &str| {
        let tag = format!("hard-eng-{version}");
        let archive = "a".repeat(64);
        format!(
            "{name} {archive} {digest} https://github.com/o/he/releases/download/{tag}/{tag}-{name}.gz\n"
        )
    };
    format!(
        "hard-eng-lock 1\n{}{}",
        line("darwin-arm64"),
        line("linux-x64")
    )
}

/// A shop site whose Biome nothing starts, as the version before left it.
fn shop() -> Vec<(&'static str, String)> {
    [
        ("package.json", ROOT),
        ("apps/web/package.json", WEB),
        ("bun.lock", BEFORE),
        ("biome.json", BIOME),
        ("apps/web/src/one.ts", TYPES),
        (".gitignore", "node_modules\n"),
    ]
    .map(|(name, text)| (name, text.to_owned()))
    .into()
}

struct World {
    dir: PathBuf,
    root: PathBuf,
}

impl World {
    /// A clone whose remote base `main` names version 1.2.0 and holds these files.
    fn new(name: &str, files: &[(&str, String)]) -> Result<World, Box<dyn Error>> {
        let dir = scratch::scratch(name)?;
        let world = World {
            root: dir.join("app"),
            dir,
        };
        let here = world.dir.clone();
        world.git(&here, &["init", "-q", "--bare", "-b", "main", "origin.git"])?;
        world.git(&here, &["clone", "-q", "origin.git", "app"])?;
        let launcher = fs::read_to_string("release/launch.sh")?;
        let settings = "{\n  \"schema_version\": 1,\n  \"base_branch\": \"main\"\n}\n";
        let base = [
            (LOCK, lock("1.2.0", "old")),
            (".he/hard-eng", launcher),
            ("hard-eng.json", settings.to_owned()),
        ];
        for (name, text) in base.iter().chain(files) {
            write(&world.root, name, text)?;
        }
        let launcher = world.root.join(".he/hard-eng");
        fs::set_permissions(launcher, fs::Permissions::from_mode(0o755))?;
        world.commit(&world.root, "base")?;
        world.git(&world.root, &["push", "-q", "origin", "HEAD:main"])?;
        world.git(&world.root, &["remote", "set-head", "origin", "main"])?;
        // The new version is this program, so that its checks are those of the move.
        let built = env!("CARGO_BIN_EXE_hard-eng");
        let digest = sha256_hex(&fs::read(built)?);
        let named = lock("1.3.0", "new").replace(&sha256_hex(b"new"), &digest);
        fs::write(world.dir.join("release.lock"), named)?;
        let place = world.dir.join("data/hard-eng/programs").join(digest);
        fs::create_dir_all(&place)?;
        let program = place.join("hard-eng");
        if fs::hard_link(built, &program).is_err() {
            fs::copy(built, &program)?;
        }
        Ok(world)
    }

    fn command(&self, program: &str, dir: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(dir)
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.dir)
            .env("XDG_DATA_HOME", self.dir.join("data"));
        // The program runs as on the machine of a writer, also when the tests run in a job of a host.
        command.env_remove("CI").env_remove("GITLAB_CI");
        for (name, _) in std::env::vars_os() {
            if name.as_encoded_bytes().starts_with(b"GITHUB_") {
                command.env_remove(name);
            }
        }
        for (key, value) in [("NAME", "fixture"), ("EMAIL", "fixture@example.invalid")] {
            command.env(format!("GIT_AUTHOR_{key}"), value);
            command.env(format!("GIT_COMMITTER_{key}"), value);
        }
        command
    }

    fn git(&self, dir: &Path, words: &[&str]) -> Result<String, Box<dyn Error>> {
        let git = hard_eng::git::path_text(&git_of_path()?)?.to_owned();
        let out = self.command(&git, dir).args(words).output()?;
        if !out.status.success() {
            return Err(format!("git {words:?}: {}", String::from_utf8(out.stderr)?).into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    fn commit(&self, dir: &Path, message: &str) -> Fine {
        self.git(dir, &["add", "-A"])?;
        self.git(dir, &["commit", "-q", "-m", message])?;
        Ok(())
    }

    fn run(&self, dir: &Path, words: &[&str]) -> Result<String, Box<dyn Error>> {
        let path = std::env::var("PATH")?;
        let out = self
            .command(env!("CARGO_BIN_EXE_hard-eng"), dir)
            .env("PATH", path)
            .args(words)
            .output()?;
        Ok(String::from_utf8(out.stdout)? + &String::from_utf8(out.stderr)?)
    }

    fn moved(&self) -> Result<String, Box<dyn Error>> {
        self.run(
            &self.root,
            &["pin", "move", "../release.lock", "--into", "../new"],
        )
    }

    fn new_folder(&self) -> PathBuf {
        self.dir.join("new")
    }

    /// The subjects of the commits of the move, the newest first.
    fn commits(&self) -> Result<String, Box<dyn Error>> {
        self.git(
            &self.new_folder(),
            &["log", "--format=%s", "origin/main..HEAD"],
        )
    }

    fn held(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.new_folder().join(name)).ok()
    }
}

fn git_of_path() -> Result<PathBuf, Box<dyn Error>> {
    let path = std::env::var_os("PATH").ok_or("no PATH")?;
    std::env::split_paths(&path)
        .map(|folder| folder.join("git"))
        .find(|git| git.is_file())
        .ok_or_else(|| "no git".into())
}

fn write(root: &Path, name: &str, text: &str) -> Fine {
    let path = root.join(name);
    fs::create_dir_all(path.parent().ok_or("no folder")?)?;
    Ok(fs::write(path, text)?)
}

/// The files of the shop with these beside them or in the place of those of the same name.
fn shop_with(more: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut files = shop();
    for (name, text) in more {
        files.retain(|(held, _)| held != name);
        files.push((*name, (*text).to_owned()));
    }
    files
}

const TWO: &str = "chore: take out old tools nothing starts\nchore: move Hard Eng to 1.3.0";
const ONE: &str = "chore: move Hard Eng to 1.3.0";

fn taken(lock_before: &str, lock_after: &str, name: &str) -> Fine {
    let world = World::new(name, &shop_with(&[("bun.lock", lock_before)]))?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, TWO, "{said}");
    assert_eq!(world.held("biome.json"), None, "{said}");
    assert_eq!(
        world.held("bun.lock").as_deref(),
        Some(lock_after),
        "{said}"
    );
    let manifest = world.held("package.json").ok_or("no manifest")?;
    assert!(!manifest.contains("biome"), "{manifest}");
    assert!(manifest.contains("\"esbuild\""), "{manifest}");
    assert!(manifest.contains("\"semver\": \"7.7.2\""), "{manifest}");
    let folder = world.new_folder();
    let message = world.git(&folder, &["log", "-1", "--format=%B"])?;
    for told in [
        TOLD,
        "Biome: biome.json, @biomejs/biome, the scripts format, lint out; nothing in this repository starts it; a host or another repository that runs it breaks",
    ] {
        assert!(message.contains(told), "{told}: {message}");
        assert!(
            said.contains(told.trim_start_matches("chore: ")) || told == TOLD,
            "{said}"
        );
    }
    for told in [
        "holds two commits on origin/main",
        "git reset --hard HEAD~1",
        &format!("git push --force-with-lease origin {NEW}"),
        "new review round",
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    assert_eq!(world.git(&folder, &["status", "--porcelain"])?, "");
    Ok(())
}

#[test]
fn pin_move_takes_out_what_nothing_starts_and_prunes_the_lock_of_bun_1_5_as_bun_writes_it() -> Fine
{
    taken(BEFORE, AFTER, "tools-150")
}

#[test]
fn the_lock_of_bun_1_4_is_pruned_as_bun_writes_it() -> Fine {
    taken(
        include_str!("data/old_tools/bun-143/before.bun.lock"),
        include_str!("data/old_tools/bun-143/after.bun.lock"),
        "tools-143",
    )
}

/// The shop with one more file, as it is moved. Says what the move said and whether Biome went.
fn moved_with(name: &str, more: &[(&'static str, &str)]) -> Result<(bool, String), Box<dyn Error>> {
    let world = World::new(name, &shop_with(more))?;
    let said = world.moved()?;
    let is_gone = world.held("biome.json").is_none();
    assert_eq!(world.commits()?, if is_gone { TWO } else { ONE }, "{said}");
    Ok((is_gone, said))
}

#[test]
fn a_tool_that_something_starts_stays_and_a_word_inside_another_keeps_nothing() -> Fine {
    let workflow = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bunx biome check .\n";
    let named_script = ROOT.replace(
        "\"lint\": \"biome lint .\"",
        "\"lint\": \"biome lint .\",\n    \"check\": \"bun run lint\"",
    );
    let prebuild = ROOT.replace("\"lint\"", "\"prebuild\"");
    let build = ROOT.replace(
        "\"lint\": \"biome lint .\"",
        "\"build\": \"biome check && next build\"",
    );
    let staged = ROOT.replace(
        "\"scripts\":",
        "\"lint-staged\": {\"*.ts\": \"biome check\"},\n  \"scripts\":",
    );
    let agents = "Run `bun run lint` before a push.\n";
    let runs = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bun run check\n";
    let prepare = ROOT.replace("\"lint\"", "\"prepare\"");
    let kept: [(&str, &[(&str, &str)]); 10] = [
        ("workflow", &[(".github/workflows/lint.yml", workflow)]),
        (
            "hook",
            &[(".githooks/pre-commit", "#!/bin/sh\nbunx biome check\n")],
        ),
        ("readme", &[("README.md", "run `bunx biome check` first\n")]),
        ("prebuild", &[("package.json", &prebuild)]),
        ("prepare", &[("package.json", &prepare)]),
        ("build", &[("package.json", &build)]),
        ("staged", &[("package.json", &staged)]),
        (
            "calls",
            &[
                ("package.json", &named_script),
                (".github/workflows/check.yml", runs),
            ],
        ),
        ("agents", &[("AGENTS.md", agents)]),
        (
            "patched",
            &[(
                "apps/web/package.json",
                "{\"name\": \"shop-web\", \"patchedDependencies\": {\"@biomejs/biome@2.2.0\": \"patches/a.patch\"}}\n",
            )],
        ),
    ];
    for (name, more) in kept {
        let (is_gone, said) = moved_with(&format!("keeps-{name}"), more)?;
        assert!(!is_gone, "{name}: {said}");
        assert!(said.contains("Biome stays: "), "{name}: {said}");
    }
    let (is_gone, said) = moved_with(
        "biometric",
        &[
            (".agents/skills/auth/SKILL.md", "Biometric sign-in.\n"),
            ("src.ts", "// biome-ignore lint: a reason\nexport {};\n"),
            (
                ".vscode/extensions.json",
                "{\"recommendations\": [\"biomejs.biome\"]}\n",
            ),
        ],
    )?;
    assert!(is_gone, "{said}");
    for told in [
        "Left as it is: src.ts names Biome",
        "Left as it is: .vscode/extensions.json names Biome",
    ] {
        assert!(said.contains(told), "{told}: {said}");
    }
    Ok(())
}

/// A name, the files of a project, and the words that the move says of the tool that stays.
type Case = (&'static str, Vec<(&'static str, String)>, &'static str);

/// A shop with one more tool beside Biome, and no lock file.
fn tool_shop(manifest: &str, more: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut files = vec![("package.json", manifest.to_owned())];
    files.extend(more.iter().map(|(name, text)| (*name, (*text).to_owned())));
    files
}

#[test]
fn eslint_and_prettier_stay_where_a_build_a_peer_or_a_word_starts_them() -> Fine {
    let next = "{\"name\": \"shop-site\", \"dependencies\": {\"next\": \"15.5.0\"}, \"devDependencies\": {\"eslint\": \"9.0.0\", \"eslint-config-next\": \"15.5.0\"}}\n";
    let css = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bunx prettier --write '**/*.css'\n";
    let prettier = "{\"name\": \"shop-site\", \"devDependencies\": {\"prettier\": \"3.6.0\"}}\n";
    let config = ("eslint.config.mjs", "export default [];\n");
    let rc = (".prettierrc", "{}\n");
    let peer_lock = "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": {\n    \"\": {\n      \"name\": \"shop-site\",\n      \"devDependencies\": {\n        \"mail-kit\": \"1.0.0\",\n        \"prettier\": \"3.6.0\",\n      },\n    },\n  },\n  \"packages\": {\n    \"mail-kit\": [\"mail-kit@1.0.0\", \"\", { \"peerDependencies\": { \"prettier\": \"3.6.0\" } }, \"sha512-aaaa\"],\n\n    \"prettier\": [\"prettier@3.6.0\", \"\", {}, \"sha512-bbbb\"],\n  }\n}\n";
    let peer = "{\"name\": \"shop-site\", \"devDependencies\": {\"mail-kit\": \"1.0.0\", \"prettier\": \"3.6.0\"}}\n";
    let other = "{\"name\": \"shop-site\", \"devDependencies\": {\"knip\": \"5.0.0\"}}\n";
    let own = "{\"lockfileVersion\": 1, \"workspaces\": {}, \"packages\": {\"knip\": []}}\n";
    let cases: [Case; 6] = [
        (
            "own",
            tool_shop(other, &[("sub/bun.lock", own)]),
            "Knip stays: sub/bun.lock holds the packages too",
        ),
        (
            "next",
            tool_shop(next, &[config]),
            "ESLint stays: Next.js before 16",
        ),
        (
            "css",
            tool_shop(prettier, &[rc, (".github/workflows/css.yml", css)]),
            "Prettier stays: ",
        ),
        (
            "prose",
            tool_shop(prettier, &[rc, ("README.md", "the prettier output\n")]),
            "Prettier stays: README.md names it",
        ),
        (
            "peer",
            tool_shop(peer, &[rc, ("bun.lock", peer_lock)]),
            "Prettier stays: mail-kit in bun.lock asks for prettier",
        ),
        (
            "npm",
            tool_shop(other, &[("package-lock.json", "{\"knip\": 1}\n")]),
            "Knip stays: package-lock.json holds the packages too",
        ),
    ];
    for (name, files, told) in cases {
        let world = World::new(&format!("stays-{name}"), &files)?;
        let said = world.moved()?;
        assert_eq!(world.commits()?, ONE, "{name}: {said}");
        assert!(said.contains(told), "{name}: {told}: {said}");
    }
    let alone = tool_shop(other, &[]);
    let world = World::new("stays-none", &alone)?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, TWO, "{said}");
    let manifest = world.held("package.json").ok_or("no manifest")?;
    assert!(!manifest.contains("knip"), "{manifest}");
    Ok(())
}

#[test]
fn a_tool_of_the_one_bun_project_in_a_folder_goes_with_its_lock() -> Fine {
    let files = [
        ("tool/update/package.json", ROOT.replace("apps/web", "web")),
        ("tool/update/web/package.json", WEB.to_owned()),
        ("tool/update/bun.lock", BEFORE.replace("apps/web", "web")),
    ];
    let world = World::new("folder", &files)?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, TWO, "{said}");
    let lock = AFTER.replace("apps/web", "web");
    assert_eq!(world.held("tool/update/bun.lock"), Some(lock), "{said}");
    Ok(())
}

#[test]
fn settings_of_fallow_and_dart_decimate_go_only_when_they_state_nothing_and_nothing_starts_them()
-> Fine {
    let workflow = "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bun x fallow@4.1.0 --fail-on-issues\n        working-directory: tool/update\n";
    let entry = "{\"entry\": [\"publish.mjs\"]}\n";
    let files = tool_shop(
        "{\"name\": \"shop-site\"}\n",
        &[
            (".github/workflows/tool.yml", workflow),
            (".fallowrc.json", entry),
            ("tool/update/.fallowrc.json", entry),
            ("old/.fallowrc.jsonc", entry),
            (
                "banned/.fallowrc.json",
                "{\"bannedDependencies\": [\"moment\"]}\n",
            ),
            (
                "layered/.fallowrc.json",
                "{\"boundaries\": {\"preset\": \"layered\"}}\n",
            ),
            (
                ".dart-decimaterc",
                "{\"cli\": {\"boundaries\": [\"a:b\"]}}\n",
            ),
            ("one/.dart-decimaterc", "{\"boundary\": [\"a:b\"]}\n"),
            ("two/dart-decimate.toml", "[health]\nhotspots = true\n"),
        ],
    );
    let world = World::new("settings", &files)?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, TWO, "{said}");
    for gone in [
        ".fallowrc.json",
        "old/.fallowrc.jsonc",
        "two/dart-decimate.toml",
    ] {
        assert_eq!(world.held(gone), None, "{gone}: {said}");
    }
    for stays in [
        "tool/update/.fallowrc.json",
        "banned/.fallowrc.json",
        "layered/.fallowrc.json",
        ".dart-decimaterc",
        "one/.dart-decimaterc",
    ] {
        assert!(world.held(stays).is_some(), "{stays}: {said}");
    }
    let rule =
        "Kept, and no check runs this rule now: banned/.fallowrc.json holds bannedDependencies";
    assert!(said.contains(rule), "{said}");
    // A document that names the program keeps the settings, as it keeps a tool.
    let documented = tool_shop(
        "{\"name\": \"shop-site\"}\n",
        &[
            ("README.md", "Run `bunx fallow` before a release.\n"),
            (".fallowrc.json", entry),
        ],
    );
    let world = World::new("documented", &documented)?;
    let said = world.moved()?;
    assert!(world.held(".fallowrc.json").is_some(), "{said}");
    Ok(())
}

#[test]
fn a_change_that_is_the_exact_removal_is_still_a_move_and_one_byte_more_is_not() -> Fine {
    let world = World::new("exact", &shop())?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, TWO, "{said}");
    let folder = world.new_folder();
    let judged = |world: &World| world.run(&folder, &["version-only", "--base", "origin/main"]);
    let yes = judged(&world)?;
    assert!(
        yes.contains("yes, this change only moves versions"),
        "{yes}"
    );
    let manifest = world.held("package.json").ok_or("no manifest")?;
    write(&folder, "package.json", &format!("{manifest} "))?;
    world.commit(&folder, "a byte")?;
    let no = judged(&world)?;
    assert!(no.contains("version-only: no."), "{no}");
    Ok(())
}

#[test]
fn the_exact_removal_owes_no_plan_and_one_byte_more_owes_one() -> Fine {
    let world = World::new("plan", &shop())?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, TWO, "{said}");
    let folder = world.new_folder();
    let owed = "no plan yet: the change is big";
    let checked = world.run(&folder, &["check", "--base", "origin/main"])?;
    assert!(!checked.contains(owed), "{checked}");
    let manifest = world.held("package.json").ok_or("no manifest")?;
    write(&folder, "package.json", &format!("{manifest} "))?;
    let checked = world.run(&folder, &["check", "--base", "origin/main"])?;
    assert!(checked.contains(owed), "{checked}");
    Ok(())
}

#[test]
fn an_edit_of_a_settings_file_of_a_tool_costs_the_brief_no_further_git_start() -> Fine {
    let starts = |name: &str| -> Result<usize, Box<dyn Error>> {
        let dir = scratch::scratch("starts")?;
        let world = World {
            root: dir.join("app"),
            dir,
        };
        let root = world.root.clone();
        fs::create_dir_all(&root)?;
        world.git(&root, &["init", "-q", "-b", "main"])?;
        write(&root, name, "export default [];\n")?;
        world.commit(&root, "base")?;
        world.git(&root, &["switch", "-q", "-c", "work"])?;
        write(&root, name, "export default [{}];\n")?;
        world.commit(&root, "edit")?;
        // A `git` that notes each start stands first on the PATH of the review.
        let log = world.dir.join("starts");
        let counted = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            hard_eng::git::path_text(&log)?,
            hard_eng::git::path_text(&git_of_path()?)?,
        );
        fs::create_dir_all(world.dir.join("bin"))?;
        program_file::program_file(&world.dir.join("bin/git"), &counted)?;
        let path = std::env::var_os("PATH").ok_or("no PATH")?;
        let folders = [world.dir.join("bin")]
            .into_iter()
            .chain(std::env::split_paths(&path));
        let out = world
            .command(env!("CARGO_BIN_EXE_hard-eng"), &root)
            .env("PATH", std::env::join_paths(folders)?)
            .args(["review", "--base", "main"])
            .output()?;
        let brief = String::from_utf8(out.stdout)?;
        assert!(brief.contains(name), "{brief}");
        Ok(fs::read_to_string(log)?.lines().count())
    };
    assert_eq!(starts("eslint.config.mjs")?, starts("paint.config.mjs")?);
    Ok(())
}

#[test]
fn the_brief_leaves_the_lock_out_only_for_the_exact_removal() -> Fine {
    let moved = World::new("brief-moved", &shop())?;
    moved.moved()?;
    // A project with no lock file of Hard Eng asks no check before its review.
    let dir = scratch::scratch("brief")?;
    let world = World {
        root: dir.join("app"),
        dir,
    };
    let root = world.root.clone();
    fs::create_dir_all(&root)?;
    world.git(&root, &["init", "-q", "-b", "main"])?;
    for (name, text) in shop() {
        write(&root, name, &text)?;
    }
    world.commit(&root, "base")?;
    world.git(&root, &["switch", "-q", "-c", "work"])?;
    for name in ["package.json", "bun.lock"] {
        write(&root, name, &moved.held(name).ok_or("not moved")?)?;
    }
    fs::remove_file(root.join("biome.json"))?;
    world.commit(&root, "take out")?;
    let proven = "bun.lock: only the entries of the removed packages, proven by Hard Eng";
    let lock_line = "-    \"@biomejs/biome\": [";
    let brief = world.run(&root, &["review", "--base", "main"])?;
    assert!(brief.contains(proven), "{brief}");
    assert!(!brief.contains(lock_line), "{brief}");
    assert!(
        brief.contains("-    \"@biomejs/biome\": \"2.2.0\","),
        "{brief}"
    );
    assert!(
        brief.contains("diff --git a/biome.json b/biome.json"),
        "{brief}"
    );
    let held = fs::read_to_string(root.join("bun.lock"))?;
    write(&root, "bun.lock", &format!("{held}\n"))?;
    world.commit(&root, "a byte")?;
    let brief = world.run(&root, &["review", "--base", "main"])?;
    assert!(!brief.contains(proven), "{brief}");
    assert!(brief.contains(lock_line), "{brief}");
    Ok(())
}

#[test]
fn a_removal_that_cannot_be_committed_leaves_the_move_alone_and_install_takes_nothing_out() -> Fine
{
    let world = World::new("refused", &shop())?;
    let hook =
        "#!/bin/sh\nif git diff --cached --name-only | grep -qx biome.json; then exit 1; fi\n";
    program_file::program_file(&world.root.join(".git/hooks/pre-commit"), hook)?;
    let said = world.moved()?;
    assert_eq!(world.commits()?, ONE, "{said}");
    assert!(
        said.contains("old tools not taken out: the commit was refused"),
        "{said}"
    );
    let folder = world.new_folder();
    assert_eq!(world.git(&folder, &["status", "--porcelain"])?, "");
    assert_eq!(world.held("biome.json").as_deref(), Some(BIOME));
    world.run(&world.root, &["install"])?;
    assert_eq!(fs::read_to_string(world.root.join("biome.json"))?, BIOME);
    Ok(())
}
