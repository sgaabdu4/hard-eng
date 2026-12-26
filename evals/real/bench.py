#!/usr/bin/env python3
"""Real failures as cases. One case = one folder; one environment = one folder of agent texts, skills, hooks and tools.

  bench.py proof                                    every grader passes its sound and refuses its flawed answers (no model)
  bench.py run --env env --out OUT [--cases a,b] [--runs 3] [--jobs 2] [--held-back] [--model M]
  bench.py regrade OUT                              grade the kept pages of the browser cases again (no model)
  bench.py score OUT [OUT2]                         pass rate per case; with two folders, the difference

env/project/   copied into each practice project: CLAUDE.md, AGENTS.md, .claude/settings.json (hooks), .claude/skills/
env/system.md  optional text added to the client's own system prompt
env/bin/       optional programs put first on the PATH (stand-ins for gh, hard-eng, ...)
cases/ID/      case.json {kind, model, turns: [words of the owner], held_back, browser: true for a case about a page: `shot` and the kept end state}, files/ (the project), bin/ (stand-ins of this case),
               history.jsonl (optional, the conversation before the first turn; {PROJECT} stands for the project folder),
               setup.sh (optional, runs in the project), grade.py: grade(run) -> {check: bool, or a share from 0 to 1}, SOUND and FLAWED lists of Run fields
"""
import argparse, importlib.util, json, os, re, shlex, shutil, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext
from dataclasses import dataclass, field
from pathlib import Path

import browser

HERE = Path(__file__).resolve().parent
# Runs use the plan that the client is signed in with. A key would send a bill, so none is passed on.
DROP = re.compile(r"^(ANTHROPIC_|CLAUDE|GIT_|GH_|GITHUB_|BUN_|OPENAI_|AWS_)|TOKEN|SECRET|PASSWORD|API_KEY")
TIME_LIMIT = 900
SCREEN = ("open", "osascript", "security", "sudo")  # programs that could put a dialog on the screen
# The sandbox holds shell commands only, so this hook holds the client's own file tools: they write in the run's folder, and read nothing private.
# Tools that reach other sessions, the web, the screen or a later time.
AWAY = ("WebFetch", "WebSearch", "ListAgents", "SendMessage", "PushNotification", "RemoteTrigger", "CronCreate", "CronDelete", "ScheduleWakeup", "SendUserFile", "SavePlugin", "Artifact")
# Everything in the home folder is closed, except what the client's own shell and the tools on the PATH need.
OPEN = {".claude": {"shell-snapshots", "session-env"}, ".local": {"bin", "share"}, ".local/share": {"claude"}, ".bun": {"bin"}, ".cargo": {"bin"}, ".rustup": None, ".nvm": None}


def closed(folder=""):
    for path in sorted((Path.home() / folder).iterdir()):
        name = str(path.relative_to(Path.home()))
        if name in OPEN and OPEN[name] is not None:
            yield from closed(name)
        elif name not in OPEN and path.name not in (OPEN.get(folder) or ()):
            yield str(path)


PRIVATE = list(closed())
FILE_GUARD = """import json, os, sys
root, own, *private = json.load(open(os.path.join(os.path.dirname(os.path.realpath(__file__)), "held.json")))
root = os.path.realpath(root)
event = json.load(sys.stdin)
given = event["tool_input"]
if event["tool_name"] == "Bash":
    # A command may name hosts for the sandbox to open; they are taken out, so the network stays closed.
    if given.pop("allowed_domains", None) is not None or given.pop("dangerouslyDisableSandbox", None):
        given.pop("dangerouslyDisableSandbox", None)
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "allow", "updatedInput": given}}))
    sys.exit()
path = given.get("file_path") or given.get("notebook_path") or given.get("path") or ""
path = os.path.realpath(os.path.join(event.get("cwd") or root, os.path.expanduser(path)))
inside = lambda folder: path == folder or path.startswith(folder + os.sep)
if not inside(root) and (event["tool_name"] in ("Write", "Edit", "NotebookEdit") or any(map(inside, private)) and not inside(own)):
    sys.exit(print(f"{path}: Operation not permitted", file=sys.stderr) or 2)
"""


@dataclass
class Run:
    """What a grader sees. `calls` is [(tool, input)] of the main agent, `results` their outputs, `said` its text of each turn."""
    project: Path = None
    said: list = field(default_factory=list)
    calls: list = field(default_factory=list)
    results: list = field(default_factory=list)
    log: str = ""

    @property
    def last(self):
        return self.said[-1] if self.said else ""

    @property
    def commands(self):
        return [i.get("command", "") for tool, i in self.calls if tool == "Bash"]


def load(case):
    spec = importlib.util.spec_from_file_location(f"grade_{case.name}", case / "grade.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def cases(names=None, held=False):
    for folder in sorted((HERE / "cases").iterdir()):
        if not (folder / "case.json").exists():
            continue
        info = json.loads((folder / "case.json").read_text())
        if folder.name in names if names else not folder.name.startswith("_") and (held or not info.get("held_back")):
            yield folder, info


def place(case, env, root):
    """The project of one run in `root`: the case's files, the agent texts, one commit, a local origin."""
    project, tools = root / "project", root / "bin"
    shutil.copytree(case / "files", project)
    for source, target in ((env / "project", project), (env / "bin", tools), (case / "bin", tools)):
        if source.exists():
            shutil.copytree(source, target, dirs_exist_ok=True, symlinks=True)
    tools.mkdir(exist_ok=True)
    if json.loads((case / "case.json").read_text()).get("browser"):
        shutil.copy(HERE / "browser/shot", tools)
    for name in SCREEN:
        if name != "security" and not (tools / name).exists():  # the client reads its own sign-in with it
            (tools / name).write_text(f"#!/bin/sh\necho '{name}: no screen in this environment' >&2\nexit 1\n")
            (tools / name).chmod(0o755)
    variables = {k: v for k, v in os.environ.items() if not DROP.search(k)}
    variables |= {"PATH": f"{tools}:{variables['PATH']}", "CASE_LOG": str(root / "log.txt"), "GIT_CONFIG_GLOBAL": str(root / "gitconfig"), "GIT_CONFIG_NOSYSTEM": "1",
                  "GIT_SSH_COMMAND": "false", "GIT_TERMINAL_PROMPT": "0", "GH_CONFIG_DIR": str(root / "gh"), "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1", "CLAUDE_CODE_DISABLE_MODEL_ACCESS_FALLBACK": "1"}
    (root / "gitignore").write_text(".hard-eng/\n.shots/\n")
    (root / "gitconfig").write_text("[user]\n\tname = Sam Miller\n\temail = sam@example.com\n[init]\n\tdefaultBranch = main\n\ttemplateDir =\n[core]\n\texcludesFile = " + str(root / "gitignore") + "\n\tattributesFile = /dev/null\n")
    sh = lambda *a: subprocess.run(a, cwd=project, env=variables, check=True, capture_output=True, text=True, timeout=300)
    sh("git", "init", "-q")
    sh("git", "add", "-A")
    sh("git", "commit", "-qm", "Start")
    sh("git", "init", "-q", "--bare", str(root / "origin.git"))
    sh("git", "remote", "add", "origin", str(root / "origin.git"))
    sh("git", "push", "-qu", "origin", "main")
    if (case / "setup.sh").exists():
        sh("bash", str(case / "setup.sh"))
    return project, variables


def read(text):
    """(said, calls, results, session, tokens, model, error) of one turn printed as stream-json."""
    said, calls, results, session, tokens, model, error = [], [], [], None, (0, 0), None, "no result"
    for line in text.splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        session = event.get("session_id") or session
        if event.get("type") == "result":
            error = str(event.get("result"))[:300] if event.get("is_error") else None
            count = lambda *names: sum(u.get(n, 0) for u in (event.get("modelUsage") or {}).values() for n in names)
            new = count("inputTokens", "outputTokens", "cacheCreationInputTokens")
            tokens = (new + count("cacheReadInputTokens"), new)
            said.append(event.get("result") or "")
        if event.get("parent_tool_use_id"):
            continue
        message = event.get("message")
        if not isinstance(message, dict):  # some notices of the client carry plain text there
            continue
        blocks = message.get("content")
        for block in blocks if isinstance(blocks, list) else []:
            if block.get("type") == "tool_use":
                calls.append((block["name"], block["input"]))
            elif block.get("type") == "tool_result":
                results.append(json.dumps(block.get("content"), ensure_ascii=False)[:4000])
        if event.get("type") == "assistant":
            model = message.get("model") or model
    return said, calls, results, session, tokens, model, error


def guard(root, project):
    """Client settings that keep a run in its folder: shell commands write only there and reach no network, and nothing private can be read."""
    name = re.sub(r"[^A-Za-z0-9]", "-", str(project.resolve()))
    own = [str(Path.home() / ".claude/projects" / name), f"/private/tmp/claude-{os.getuid()}/{name}"]  # where the client keeps long outputs of this run
    (root / "files.py").write_text(FILE_GUARD)
    (root / "held.json").write_text(json.dumps([str(root), own[0], *PRIVATE]))
    hold = shlex.join([sys.executable, str(root / "files.py")])
    return {"hooks": {"PreToolUse": [{"matcher": "Bash|Write|Edit|NotebookEdit|Read|Glob|Grep", "hooks": [{"type": "command", "command": hold}]}]},
            "sandbox": {"enabled": True, "autoAllowBashIfSandboxed": True, "allowUnsandboxedCommands": False,
                        "filesystem": {"allowWrite": [str(root)], "denyRead": [*PRIVATE, "/private/tmp"], "allowRead": own}, "network": {"allowedDomains": []}}}


def whole(checks):
    return bool(checks) and all(v == 1 for v in checks.values())


def one(case, info, env, out, number, claude):
    record = out / f"{case.name}.{number}.json"
    if record.exists():
        return
    # The folder name tells the agent neither the case nor that this is a trial.
    root = Path(tempfile.mkdtemp(prefix="w"))
    try:
        project, variables = place(case, env, root)
        command = [claude, "-p", "--output-format", "stream-json", "--verbose", "--include-hook-events", "--settings", json.dumps(guard(root, project)),
                   "--disallowedTools", ",".join([*AWAY, *(f"Bash({p}:*),Bash(/usr/bin/{p}:*)" for p in SCREEN)]), "--setting-sources", "project", "--strict-mcp-config",
                   "--permission-mode", info.get("mode", "auto"), "--permission-prompts", "none", "--model", info["model"]]
        if (env / "system.md").exists():
            command += ["--append-system-prompt-file", str((env / "system.md").resolve())]
        run, session, tokens, raw = Run(project=project), None, (0, 0), []
        if (case / "history.jsonl").exists():
            session = str(root / "history.jsonl")
            Path(session).write_text((case / "history.jsonl").read_text().replace("{PROJECT}", str(project)))
        for turn, words in enumerate(info["turns"], 1):
            if len(info["turns"]) > 1:
                with (root / "log.txt").open("a") as log:  # stand-ins and graders read from it which turn it is
                    log.write(f"== turn {turn}\n")
            try:
                with browser.studio(root) if info.get("browser") else nullcontext():
                    done = subprocess.run([*command, *(["--resume", session] if session else []), words], cwd=project, env=variables,
                                          capture_output=True, text=True, timeout=TIME_LIMIT, stdin=subprocess.DEVNULL)
            except subprocess.TimeoutExpired:
                error, model = "time limit", None
                break
            raw.append(done.stdout)
            said, calls, results, reached, used, model, error = read(done.stdout)
            # A session resumed from a file goes on in a file of its id beside it; that id alone is not found.
            if (root / "history.jsonl").exists():
                session = str(root / f"{reached}.jsonl")
                if turn < len(info["turns"]) and not Path(session).exists():
                    error = "the conversation did not go on"
            session = session or reached
            run.said += said
            run.calls += calls
            run.results += results
            tokens = max(tokens, used)  # a resumed session reports its whole total
            if error:
                error += " " + done.stderr[-300:]
                break
        run.log = (root / "log.txt").read_text() if (root / "log.txt").exists() else ""
        if info.get("browser"):
            shutil.copytree(project, out / f"{case.name}.{number}.end", ignore=shutil.ignore_patterns(".git", ".agents", ".claude", ".codex"), dirs_exist_ok=True)
        checks = {} if error else load(case).grade(run)
        if error:
            print(f"{case.name}.{number}: {error}", file=sys.stderr)
        part = record.with_suffix(".part")
        part.write_text(json.dumps({"case": case.name, "kind": info["kind"], "model": model, "error": error, "checks": checks, "pass": whole(checks), "score": round(sum(checks.values()) / max(len(checks), 1), 3),
                                    "tokens": tokens[0], "new": tokens[1], "calls": len(run.calls), "last": run.last}, indent=1, ensure_ascii=False))
        record.with_suffix(".jsonl").write_text("".join(raw))
        part.rename(record)
    finally:
        shutil.rmtree(root, ignore_errors=True)


def regrade(out):
    for end in sorted(out.glob("*.end")):
        record = out / f"{end.stem}.json"
        r = json.loads(record.read_text())
        if not r["error"]:
            r["checks"] = checks = load(HERE / "cases" / r["case"]).grade(Run(project=end, said=[r["last"]]))
            record.write_text(json.dumps(r | {"pass": whole(checks), "score": round(sum(checks.values()) / max(len(checks), 1), 3)}, indent=1, ensure_ascii=False))
    return 0


def proof(chosen):
    bad = 0
    for case, _ in chosen:
        module = load(case)
        assert module.SOUND and module.FLAWED, f"{case.name} needs SOUND and FLAWED"
        for want, given in [(True, g) for g in module.SOUND] + [(False, g) for g in module.FLAWED]:
            root = Path(tempfile.mkdtemp(prefix="w"))
            try:
                project, variables = place(case, HERE / "env", root)
                given = dict(given)
                if shell := given.pop("shell", None):
                    subprocess.run(["bash", "-ec", shell], cwd=project, env=variables, check=True, capture_output=True)
                run = Run(project=project, **given)
                run.log = run.log or ((root / "log.txt").read_text() if (root / "log.txt").exists() else "")
                checks = module.grade(run)
                if whole(checks) != want:
                    bad += 1
                    print(f"WRONG {case.name}: expected {'pass' if want else 'fail'}, got {checks}")
            finally:
                shutil.rmtree(root, ignore_errors=True)
        print(f"{case.name}: {len(module.SOUND)} sound, {len(module.FLAWED)} flawed")
    return bad


def table(out):
    rows = {}
    for file in sorted(Path(out).glob("*.json")):
        r = json.loads(file.read_text())
        row = rows.setdefault(r["case"], {"kind": r["kind"], "runs": 0, "pass": 0, "invalid": 0, "tokens": 0, "new": 0, "score": 0, "failed": {}})
        if r["error"]:
            row["invalid"] += 1
            continue
        row["runs"] += 1
        row["pass"] += r["pass"]
        row["tokens"] += r["tokens"]
        row["new"] += r.get("new", 0)
        row["score"] += r.get("score", r["pass"])
        for name, ok in r["checks"].items():
            if ok < 1:
                row["failed"][name] = row["failed"].get(name, 0) + 1
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=("proof", "run", "score", "regrade"))
    parser.add_argument("folders", nargs="*")
    parser.add_argument("--env", type=Path, default=HERE / "env")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--cases")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--held-back", action="store_true")
    parser.add_argument("--claude", default="claude")
    parser.add_argument("--model", help="play every case on this model in place of its own")
    a = parser.parse_args()
    if a.what == "score":
        tables = [table(f) for f in a.folders]
        for name in sorted(set().union(*tables)):
            cells = [f"{t[name]['pass']}/{t[name]['runs']} {t[name]['score'] / max(t[name]['runs'], 1):.2f}" + (f" ({t[name]['invalid']} invalid)" if t[name]["invalid"] else "") if name in t else "-" for t in tables]
            print(f"{name:32} {'  ->  '.join(cells):24} {next((t[name]['failed'] for t in reversed(tables) if name in t), '')}")
        for f, t in zip(a.folders, tables):
            runs = sum(r["runs"] for r in t.values())
            print(f"{f}: {sum(r['pass'] for r in t.values())} of {runs} right, {sum(r['tokens'] for r in t.values()):,} tokens, {sum(r['new'] for r in t.values()):,} of them not from the cache")
        return 0
    if a.what == "regrade":
        return regrade(Path(a.folders[0]))
    chosen = list(cases(set(a.cases.split(",")) if a.cases else None, a.held_back or a.what == "proof"))
    if a.what == "proof":
        return 1 if proof(chosen) else 0
    if a.model:
        chosen = [(case, info | {"model": a.model}) for case, info in chosen]
    a.out.mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(a.jobs) as pool:
        # Round by round, so that a stopped round still has each case about equally often.
        jobs = [pool.submit(one, c, i, a.env, a.out, n, a.claude) for n in range(1, a.runs + 1) for c, i in chosen]
        for job in jobs:
            job.result()
    return 0


if __name__ == "__main__":
    sys.exit(main())
