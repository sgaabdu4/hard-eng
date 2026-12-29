use super::command::program;
use super::scratch::scratch;
use std::error::Error;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

pub type Tested = Result<(), Box<dyn Error>>;
type Got<T> = Result<T, Box<dyn Error>>;

const IGNORED: &str = "node_modules/\nbuild/\ntarget/\ncoverage/\n.dart_tool/\n__pycache__/\n*.tsbuildinfo\n.env*\nlocal/\n*.log\n";

/// The stand-in writes each call down and answers from the files of its folder.
const DOCKER: &str = r#"#!/bin/sh
state='@STATE@'
printf '%s\n' "$*" >> "$state/calls"
if [ "$1 $2" = "context inspect" ]; then
    if [ -f "$state/endpoint" ]; then /bin/cat "$state/endpoint"; else echo unix:///var/run/docker.sock; fi
    exit 0
fi
[ -f "$state/on-ask" ] && . "$state/on-ask"
[ -f "$state/hang" ] && exec /bin/sleep 30
if [ -s "$state/fail" ]; then /bin/cat "$state/fail" >&2; exit 1; fi
if [ -f "$state/fail" ]; then echo 'Cannot connect to the Docker daemon' >&2; exit 1; fi
for last; do :; done
project=${last##*=}
case "$1 $2" in
    "ps "*) [ -f "$state/ids" ] && /bin/cat "$state/ids" ;;
    "inspect "*) /bin/cat "$state/containers.json" ;;
    "volume ls") [ -f "$state/volumes-$project" ] && /bin/cat "$state/volumes-$project" ;;
    "volume inspect") /bin/cat "$state/volumes.json" ;;
    "network rm") if [ -f "$state/busy-network" ]; then echo 'network is in use' >&2; exit 1; fi ;;
    "network ls") [ -f "$state/networks-$project" ] && /bin/cat "$state/networks-$project" ;;
    "stop "*)
        [ -f "$state/on-stop" ] && . "$state/on-stop"
        shift
        for id; do
            [ -f "$state/once-$id" ] || continue
            /bin/sed -i "/^$id\$/d" "$state/ids"
        done ;;
    "rm "*)
        shift
        for id; do
            /bin/grep -qx -- "$id" "$state/ids" && continue
            echo "No such container: $id" >&2
            exit 1
        done ;;
esac
exit 0
"#;

pub struct World {
    pub top: PathBuf,
    pub main: PathBuf,
    /// Stands for the host: it merges what a worktree pushed.
    pub host: PathBuf,
    pub docker: PathBuf,
    bin: PathBuf,
}

pub struct Told {
    pub code: Option<i32>,
    pub out: String,
    pub all: String,
}

impl Told {
    fn line(&self, start: &str) -> Option<&str> {
        self.out.lines().find(|line| {
            line.strip_prefix(start)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', ':']))
        })
    }

    pub fn kept(&self, tree: &Path, words: &str) -> Tested {
        let start = format!("hard-eng tidy: kept {}", World::shown(tree));
        let line = self
            .line(&start)
            .ok_or_else(|| format!("no line {start:?} in:\n{}", self.all))?;
        assert!(line.contains(words), "{words:?} not in {line}");
        assert!(line.contains("Next step: "), "{line}");
        assert!(tree.join(".git").exists(), "{line}");
        Ok(())
    }

    pub fn gone(&self, tree: &Path) -> Tested {
        let start = format!("hard-eng tidy: removed {}", World::shown(tree));
        self.line(&start)
            .ok_or_else(|| format!("no line {start:?} in:\n{}", self.all))?;
        Ok(())
    }
}

pub fn set_age(world: &World, tree: &Path, days: u64) -> Tested {
    let admin = PathBuf::from(world.git(tree, &["rev-parse", "--absolute-git-dir"])?);
    let then = SystemTime::now() - Duration::from_secs(days * 86_400 + 60);
    for name in ["HEAD", "index", "logs/HEAD", "commondir"] {
        let path = admin.join(name);
        if path.exists() {
            File::options().write(true).open(path)?.set_modified(then)?;
        }
    }
    Ok(())
}

fn real_git() -> Got<PathBuf> {
    let path = std::env::var_os("PATH").ok_or("no PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_file())
        .ok_or_else(|| "no git on PATH".into())
}

impl World {
    pub fn new(name: &str) -> Got<World> {
        let top = scratch(name)?.canonicalize()?;
        let world = World {
            main: top.join("main"),
            host: top.join("host"),
            docker: top.join("docker-state"),
            bin: top.join("bin"),
            top,
        };
        for folder in ["bin", "docker-state", "home", "tmp", "origin.git"] {
            fs::create_dir(world.top.join(folder))?;
        }
        symlink(real_git()?, world.bin.join("git"))?;
        symlink("/usr/bin/nice", world.bin.join("nice"))?;
        world.stand_in()?;
        let origin = world.top.join("origin.git");
        world.git(&origin, &["init", "-q", "--bare", "-b", "main"])?;
        world.git(&world.top, &["clone", "-q", World::text(&origin)?, "host"])?;
        world.git(&world.host, &["checkout", "-q", "-B", "main"])?;
        fs::write(world.host.join(".gitignore"), IGNORED)?;
        world.commit(&world.host, "README.md", "first\n")?;
        world.commit(&world.host, "compose.yaml", "services: {}\n")?;
        world.push_host()?;
        world.git(&world.top, &["clone", "-q", World::text(&origin)?, "main"])?;
        Ok(world)
    }

    pub fn stand_in(&self) -> Tested {
        let script = self.bin.join("docker");
        fs::write(
            &script,
            DOCKER.replace("@STATE@", World::text(&self.docker)?),
        )?;
        fs::set_permissions(script, fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    /// Runs `script` before each Git command whose folder or words match `place`, a pattern of the shell.
    pub fn before_git(&self, place: &str, script: &str) -> Tested {
        let git = self.bin.join("git");
        let real = fs::read_link(&git)?;
        fs::remove_file(&git)?;
        let text = format!(
            "#!/bin/sh\ncase \"$PWD $*\" in {place}) {script} ;; esac\nexec {} \"$@\"\n",
            World::shown(&real)
        );
        fs::write(&git, text)?;
        Ok(fs::set_permissions(git, fs::Permissions::from_mode(0o755))?)
    }

    pub fn no_docker(&self) -> Tested {
        Ok(fs::remove_file(self.bin.join("docker"))?)
    }

    pub fn text(path: &Path) -> Got<&str> {
        Ok(hard_eng::git::path_text(path)?)
    }

    pub fn shown(path: &Path) -> String {
        hard_eng::git::shell_word(path)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.top.join(name)
    }

    pub fn git(&self, dir: &Path, args: &[&str]) -> Got<String> {
        let out = hard_eng::work::tool_command(Path::new("git"), dir)
            .args(["-c", "user.name=fixture"])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(["-c", "protocol.file.allow=always"])
            .args(args)
            .output()?;
        if !out.status.success() {
            let why = String::from_utf8(out.stderr)?;
            return Err(format!("git {args:?}: {why}").into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_owned())
    }

    pub fn write(&self, tree: &Path, name: &str, text: &str) -> Tested {
        let path = tree.join(name);
        fs::create_dir_all(path.parent().ok_or("no folder")?)?;
        Ok(fs::write(path, text)?)
    }

    pub fn commit(&self, tree: &Path, name: &str, text: &str) -> Tested {
        self.write(tree, name, text)?;
        self.git(tree, &["add", "-A"])?;
        self.git(tree, &["commit", "-q", "-m", name])?;
        Ok(())
    }

    /// A new worktree on a new branch, with no commit of its own.
    pub fn add(&self, branch: &str) -> Got<PathBuf> {
        let tree = self.path(&format!("wt-{branch}"));
        let args = ["worktree", "add", "-q", "--no-track", "-b", branch];
        self.git(
            &self.main,
            &[&args[..], &[World::text(&tree)?, "origin/main"]].concat(),
        )?;
        Ok(tree)
    }

    /// A worktree with one commit that only it has.
    pub fn work(&self, branch: &str, file: &str) -> Got<PathBuf> {
        let tree = self.add(branch)?;
        self.commit(&tree, file, &format!("{branch}\n"))?;
        Ok(tree)
    }

    /// A worktree whose commit the base of origin holds. `fetch` makes it known here.
    pub fn merged(&self, branch: &str) -> Got<PathBuf> {
        let tree = self.work(branch, &format!("{branch}.txt"))?;
        self.squash(branch)?;
        Ok(tree)
    }

    pub fn push_host(&self) -> Tested {
        self.git(&self.host, &["push", "-q", "origin", "main"])?;
        Ok(())
    }

    /// The branch comes to the host, and `how` puts it on the base there.
    fn land(&self, branch: &str, how: &[&[&str]]) -> Got<String> {
        self.git(&self.main, &["push", "-q", "origin", branch])?;
        self.git(&self.host, &["fetch", "-q", "origin"])?;
        for step in how {
            self.git(&self.host, step)?;
        }
        self.push_host()?;
        self.git(&self.host, &["rev-parse", "HEAD"])
    }

    pub fn squash(&self, branch: &str) -> Got<String> {
        let from = format!("origin/{branch}");
        self.land(
            branch,
            &[
                &["merge", "-q", "--squash", &from],
                &["commit", "-q", "-m", branch],
            ],
        )
    }

    pub fn merge(&self, branch: &str) -> Got<String> {
        let from = format!("origin/{branch}");
        self.land(branch, &[&["merge", "-q", "--no-ff", "-m", branch, &from]])
    }

    pub fn rebase(&self, branch: &str) -> Got<String> {
        let from = format!("origin/{branch}");
        self.land(branch, &[&["cherry-pick", &from]])
    }

    pub fn revert(&self, commit: &str) -> Tested {
        self.git(&self.host, &["revert", "--no-edit", commit])?;
        self.push_host()
    }

    pub fn revert_merge(&self, commit: &str) -> Tested {
        self.git(&self.host, &["revert", "--no-edit", "-m", "1", commit])?;
        self.push_host()
    }

    pub fn fetch(&self) -> Tested {
        self.git(&self.main, &["fetch", "-q", "origin"])?;
        Ok(())
    }

    pub fn has_branch(&self, branch: &str) -> Got<bool> {
        let found = self.git(&self.main, &["branch", "--list", branch])?;
        Ok(!found.is_empty())
    }

    pub fn age_origin(&self, days: u64) -> Tested {
        let then = SystemTime::now() - Duration::from_secs(days * 86_400 + 60);
        let git = self.main.join(".git");
        let names = [
            "FETCH_HEAD",
            "packed-refs",
            "refs/remotes/origin/main",
            "logs/refs/remotes/origin/main",
        ];
        for name in names {
            let path = git.join(name);
            if path.exists() {
                File::options().write(true).open(path)?.set_modified(then)?;
            }
        }
        Ok(())
    }

    /// The data folder of the program in this thread.
    pub fn data(&self) -> Got<PathBuf> {
        let command = program()?;
        let data = command
            .get_envs()
            .find(|(name, _)| *name == "XDG_DATA_HOME")
            .and_then(|(_, value)| value)
            .ok_or("no data folder")?;
        Ok(Path::new(data).join("hard-eng"))
    }

    pub fn plant_booking(&self, data: &Path, tree: &Path, pid: u32) -> Tested {
        let start = fs::read_to_string(format!("/proc/{pid}/stat")).map_or(Ok(1), |text| {
            let after = text.rsplit(')').next().unwrap_or_default();
            after
                .split_whitespace()
                .nth(19)
                .unwrap_or_default()
                .parse::<u64>()
        })?;
        let table = data.join("bookings/table.json");
        let mut value: serde_json::Value = match fs::read(&table) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(_) => serde_json::json!({"costs": {}, "leases": {}}),
        };
        value["leases"][format!("{pid}-1")] = serde_json::json!({
            "owner": {"pid": pid, "start": start},
            "project": "p", "job": "js-test",
            "cost": {"shared": 0, "worker": 0}, "workers": 1, "booked": 1,
            "groups": [], "finished": false, "folder": World::text(tree)?,
        });
        fs::create_dir_all(data.join("bookings"))?;
        Ok(fs::write(table, serde_json::to_vec(&value)?)?)
    }

    pub fn review_lock(&self, data: &Path, branch: &str) -> Got<PathBuf> {
        let common = self.main.join(".git");
        let repository = hard_eng::tools::sha256_hex(common.as_os_str().as_encoded_bytes());
        let folder = data.join("reviews").join(repository);
        fs::create_dir_all(&folder)?;
        let name = hard_eng::tools::sha256_hex(branch.as_bytes());
        Ok(folder.join(format!("{name}.lock")))
    }

    /// The library is a project of its own, and `vendor/lib` of the project is it.
    pub fn add_submodule(&self) -> Tested {
        let origin = self.path("lib.git");
        fs::create_dir(&origin)?;
        self.git(&origin, &["init", "-q", "--bare", "-b", "main"])?;
        self.git(&self.top, &["clone", "-q", World::text(&origin)?, "lib"])?;
        let lib = self.path("lib");
        self.git(&lib, &["checkout", "-q", "-B", "main"])?;
        self.write(&lib, ".gitignore", "secret\nnode_modules/\n")?;
        self.commit(&lib, "lib.txt", "lib\n")?;
        self.git(&lib, &["push", "-q", "origin", "main"])?;
        let add = [
            "submodule",
            "add",
            "-q",
            World::text(&origin)?,
            "vendor/lib",
        ];
        self.git(&self.host, &add)?;
        self.git(&self.host, &["commit", "-q", "-m", "library"])?;
        self.push_host()?;
        self.fetch()?;
        self.git(&self.main, &["merge", "-q", "--ff-only", "origin/main"])?;
        self.git(&self.main, &["submodule", "update", "-q", "--init"])?;
        Ok(())
    }

    /// Containers as `docker inspect` gives them: id, image, compose project, working folder, volumes.
    /// Compose was started with the `compose.yaml` of the working folder.
    pub fn containers(&self, list: &[(&str, &str, &str, &Path, &[&str])]) -> Tested {
        let mut ids = String::new();
        let mut all = Vec::new();
        for (id, image, project, folder, volumes) in list {
            ids.push_str(&format!("{id}\n"));
            let mounts: Vec<serde_json::Value> = volumes
                .iter()
                .map(|name| serde_json::json!({"Type": "volume", "Name": name}))
                .collect();
            all.push(serde_json::json!({
                "Id": id, "Image": image, "Mounts": mounts,
                "Config": {"Labels": {
                    "com.docker.compose.project": project,
                    "com.docker.compose.project.working_dir": World::text(folder)?,
                    "com.docker.compose.project.config_files":
                        World::text(&folder.join("compose.yaml"))?,
                }},
            }));
        }
        fs::write(self.docker.join("ids"), ids)?;
        Ok(fs::write(
            self.docker.join("containers.json"),
            serde_json::to_vec(&all)?,
        )?)
    }

    /// Sets one label of one container, or takes it away.
    pub fn label(&self, id: &str, name: &str, value: Option<&str>) -> Tested {
        let file = self.docker.join("containers.json");
        let mut all: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(&file)?)?;
        let one = all.iter_mut().find(|one| one["Id"] == id);
        let labels = one
            .and_then(|one| one["Config"]["Labels"].as_object_mut())
            .ok_or("no such container")?;
        let name = format!("com.docker.compose.{name}");
        match value {
            Some(value) => labels.insert(name, value.into()),
            None => labels.remove(&name),
        };
        Ok(fs::write(file, serde_json::to_vec(&all)?)?)
    }

    /// The container was started with `--rm`, so Docker removes it when it stops.
    pub fn removes_itself(&self, id: &str) -> Tested {
        let file = self.docker.join("containers.json");
        let mut all: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(&file)?)?;
        let one = all.iter_mut().find(|one| one["Id"] == id);
        one.ok_or("no such container")?["HostConfig"] = serde_json::json!({"AutoRemove": true});
        fs::write(self.docker.join(format!("once-{id}")), "")?;
        Ok(fs::write(file, serde_json::to_vec(&all)?)?)
    }

    /// The volumes and the networks that carry the label of one compose project.
    pub fn project(&self, name: &str, volumes: &[&str], networks: &[&str]) -> Tested {
        let lines = |names: &[&str]| {
            names
                .iter()
                .map(|one| format!("{one}\n"))
                .collect::<String>()
        };
        fs::write(self.docker.join(format!("volumes-{name}")), lines(volumes))?;
        fs::write(
            self.docker.join(format!("networks-{name}")),
            lines(networks),
        )?;
        Ok(())
    }

    pub fn volumes(&self, made: &[(&str, &str)]) -> Tested {
        let all: Vec<serde_json::Value> = made
            .iter()
            .map(|(name, at)| serde_json::json!({"Name": name, "CreatedAt": at}))
            .collect();
        Ok(fs::write(
            self.docker.join("volumes.json"),
            serde_json::to_vec(&all)?,
        )?)
    }

    pub fn calls(&self) -> Vec<String> {
        let text = fs::read_to_string(self.docker.join("calls")).unwrap_or_default();
        text.lines().map(str::to_owned).collect()
    }

    pub fn tidy(&self) -> Got<Told> {
        self.tidy_from(&self.main, &[])
    }

    /// PATH holds only Git and the stand-in, so no test reaches a real container engine.
    pub fn tidy_from(&self, folder: &Path, more: &[&str]) -> Got<Told> {
        self.program_in(folder, &[&["tidy"], more].concat())
    }

    /// Gives an event of the client to the hook.
    pub fn hook(&self, event: &serde_json::Value) -> Tested {
        let mut child = self
            .command(&self.main, &["hook"])?
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()?;
        let mut words = child.stdin.take().ok_or("no input")?;
        words.write_all(event.to_string().as_bytes())?;
        drop(words);
        assert!(child.wait()?.success());
        Ok(())
    }

    pub fn program_in(&self, folder: &Path, words: &[&str]) -> Got<Told> {
        let out = self.command(folder, words)?.output()?;
        let stdout = String::from_utf8(out.stdout)?;
        let all = format!("{stdout}{}", String::from_utf8(out.stderr)?);
        Ok(Told {
            code: out.status.code(),
            out: stdout,
            all,
        })
    }

    fn command(&self, folder: &Path, words: &[&str]) -> Got<Command> {
        let mut command = program()?;
        command
            .args(words)
            .current_dir(folder)
            .env("PATH", &self.bin)
            .env("HOME", self.top.join("home"))
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("DOCKER_HOST")
            .env_remove("DOCKER_CONTEXT")
            .env("TMPDIR", self.top.join("tmp"));
        Ok(command)
    }
}
