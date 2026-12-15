"""Create a new project from its stack's official scaffold plus Hard Eng's starter files."""

import json
import math
import os
import re
import shlex
import shutil
import subprocess
import tomllib
from pathlib import Path
from tempfile import TemporaryDirectory

import yaml
from tool_setup import RELEASE_AGE_SECONDS

SOURCE = Path(__file__).resolve().parent
SCAFFOLDS = {
    "flutter": ["flutter", "create", "--empty", "--project-name", "app", "."],
    "nextjs": [
        *("bun", "x", "create-next-app@16.4.0", ".", "--ts", "--app", "--use-bun"),
        *("--biome", "--tailwind", "--no-src-dir", "--import-alias", "@/*"),
        *("--disable-git", "--no-agent-feedback", "--skip-install", "--yes"),
    ],
    "opennext": [
        *("bun", "x", "create-cloudflare@2.73.3", "."),
        "--template=github:opennextjs/opennextjs-cloudflare/create-cloudflare/next#adb4f68c7c957be53412fba0c1d8266e81b27d28",
        *("--no-deploy", "--no-git", "--no-agents", "--no-auto-update"),
    ],
    "vite": ["bun", "x", "create-vite@9.2.1", ".", "--template", "react-ts"],
    # uv 0.12 builds apps as packages; the starter needs a root main.py on the test path.
    "python": ["uv", "init", "--quiet", "--app", "--no-package"],
}
MERGED = {".gitignore", ".gitattributes"}
ASIDE = "hard-eng-new-kept"
REMOVED = {"opennext": ["eslint.config.mjs"], "vite": [".oxlintrc.json"]}
# The scaffold's screen styles hold typed colours and sizes, which HE-UI-SOURCE refuses; the starter's own screen replaces them.
REPLACED_SCREEN = {
    "vite": [
        "src/App.css",
        "src/index.css",
        "src/assets/hero.png",
        "src/assets/react.svg",
        "src/assets/vite.svg",
        "public/icons.svg",
    ]
}
FLUTTER_BOOT = '<script src="flutter_bootstrap.js" async></script>'
EARLY_SHELLS = {
    "vite": (
        "index.html",
        '<div id="root"></div>',
        '<div id="root"><main data-early-shell><h1>Get started</h1></main></div>',
    ),
    "flutter": (
        "web/index.html",
        FLUTTER_BOOT,
        (
            '<p data-early-shell style="margin:45vh 0;text-align:center;font-family:sans-serif">Count: 0</p>\n'
            '  <script>addEventListener("flutter-first-frame", () => '
            'document.querySelector("[data-early-shell]")?.remove());</script>\n'
            f"  {FLUTTER_BOOT}"
        ),
    ),
}
RUNNER_TESTS = (
    "ios/RunnerTests/RunnerTests.swift",
    "macos/RunnerTests/RunnerTests.swift",
)
TEMPLATE_COMMENT = re.compile(r"^[ \t]*//.*\n", re.MULTILINE)
ANY_CONSTRAINT = re.compile(r"^(  ([a-z0-9_]+)): any$", re.MULTILINE)
SDK_CONSTRAINT = re.compile(r"^  sdk: (\S+)$", re.MULTILINE)
BUN_AGE_DURATION = re.compile(r"([0-9.]+)\s*([a-z]+)", re.ASCII)
BUN_AGE_UNIT_SECONDS = {
    **dict.fromkeys(("", "s", "sec", "secs", "second", "seconds"), 1),
    **dict.fromkeys(("m", "min", "mins", "minute", "minutes"), 60),
    **dict.fromkeys(("h", "hr", "hrs", "hour", "hours"), 3600),
    **dict.fromkeys(("d", "day", "days"), 86400),
    **dict.fromkeys(("w", "week", "weeks"), 604800),
}
GENERATED = {"opennext": [["bun", "run", "cf-typegen"]]}
EMPTY_REPOSITORY = (
    "No supported project manifest found. New project: ask the user which type to create "
    "(Python, Flutter, Next.js, OpenNext on Cloudflare or React + Vite) unless their request says. "
    "For a web app, never default to Next.js: suggest it only for public pages that need "
    "search ranking or fast first load, and React + Vite for apps behind a login, internal "
    "tools and apps with a separate backend. Then rerun the setup command with "
    "`sh -s -- --new STACK` (flutter, nextjs, opennext, vite or python): it creates the project with "
    "the official scaffold, adds starter tests and checks, pins each package to an exact "
    "version, commits, and installs Hard Eng."
)


def run(root: Path, command: list[str], *, env: dict[str, str] | None = None) -> None:
    subprocess.run(command, cwd=root, stdin=subprocess.DEVNULL, env=env, check=True)


def merged_package(text: str, starter: dict[str, dict[str, str | None]]) -> str:
    """Add the starter's scripts and devDependencies; a null value removes the key."""
    manifest = json.loads(text)
    for section, values in starter.items():
        current = manifest.setdefault(section, {})
        for key, value in values.items():
            if value is None:
                current.pop(key, None)
            else:
                current[key] = value
    return json.dumps(manifest, indent=2) + "\n"


def pinned_pubspec(text: str, lock: dict[str, dict[str, dict[str, str]]]) -> str:
    """Replace each `any` constraint with the version pub resolved."""
    packages = lock["packages"]
    return ANY_CONSTRAINT.sub(
        lambda match: f"{match[1]}: {packages[match[2]]['version']}", text
    )


def copy_starter(root: Path, stack: str) -> None:
    starter = SOURCE / ".agents/starters" / stack
    for path in sorted(starter.rglob("*")):
        if not path.is_file():
            continue
        target = root / path.relative_to(starter)
        text = path.read_text()
        if path.name == "package.json":
            text = merged_package(target.read_text(), json.loads(text))
        elif path.name == "pubspec.yaml":
            sdk = SDK_CONSTRAINT.search(target.read_text())
            text = text.replace("sdk: SDK", f"sdk: {sdk[1] if sdk else 'SDK'}")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text)


def add_early_shell(root: Path, stack: str) -> None:
    """Show the starter screen in the HTML entry before the app's code runs (HE-UI-SOURCE early shell): React replaces it on its first render, and Flutter's first-frame event removes it."""
    if stack not in EARLY_SHELLS:
        return
    name, empty, shell = EARLY_SHELLS[stack]
    path = root / name
    if path.is_file() and empty in (text := path.read_text()):
        path.write_text(text.replace(empty, shell, 1))


def titled_svgs(root: Path) -> None:
    """Give each scaffold image the title Biome's accessibility rule requires."""
    for path in sorted((root / "public").glob("*.svg")):
        text = path.read_text()
        if "<title>" not in text:
            start = text.index(">", text.index("<svg")) + 1
            path.write_text(f"{text[:start]}<title>{path.stem}</title>{text[start:]}")


def bun_release_age() -> int | float:
    folder = Path(os.environ.get("XDG_CONFIG_HOME", ""))
    if not folder.is_absolute():
        folder = Path(os.environ.get("HOME", ""))
    if not folder.is_absolute():
        return RELEASE_AGE_SECONDS
    try:
        settings = tomllib.loads((folder / ".bunfig.toml").read_text())
    except (OSError, ValueError):
        return RELEASE_AGE_SECONDS
    install = settings.get("install", {})
    value = install.get("minimumReleaseAge", 0) if isinstance(install, dict) else 0
    unit = ""
    if isinstance(value, str) and (duration := BUN_AGE_DURATION.fullmatch(value)):
        value, unit = duration.groups()
    if isinstance(value, int | float | str):
        try:
            seconds = float(value) * BUN_AGE_UNIT_SECONDS.get(unit, 0)
        except (ValueError, OverflowError):
            return RELEASE_AGE_SECONDS
        if math.isfinite(seconds) and seconds > RELEASE_AGE_SECONDS:
            return seconds
    return RELEASE_AGE_SECONDS


def bun_runtime(root: Path) -> tuple[str, str]:
    query = "console.log(JSON.stringify([process.execPath, Bun.version]))"
    executable, version = json.loads(
        subprocess.check_output(["bun", "-e", query], cwd=root, text=True)
    )
    return executable, version


def scaffold_web(root: Path, command: list[str]) -> None:
    _, _, package, *arguments = command
    name, version = package.rsplit("@", 1)
    executable, bun_version = bun_runtime(root)
    env = os.environ | {"npm_config_user_agent": f"bun/{bun_version}"}
    config = f"[install]\nminimumReleaseAge = {bun_release_age()}\n"
    with TemporaryDirectory() as folder:
        workspace = Path(folder).resolve()
        config_path = workspace / "bunfig.toml"
        config_path.write_text(config)
        (workspace / "package.json").write_text(
            json.dumps({"private": True, "dependencies": {name: version}})
        )
        run(workspace, [executable, "install"], env=env)
        if name == "create-cloudflare":
            shim = workspace / "bun"
            shim.write_text(
                '#!/bin/sh\ncase "$1" in\n'
                f'install|add) set -- "$@" --config={shlex.quote(str(config_path))} ;;\n'
                f'esac\nexec {shlex.quote(executable)} "$@"\n'
            )
            shim.chmod(0o755)
            env["PATH"] = os.pathsep.join((str(workspace), env.get("PATH", os.defpath)))
        run(root, [str(workspace / "node_modules/.bin" / name), *arguments], env=env)
    (root / "bunfig.toml").write_text(config)


def finish_web(root: Path) -> None:
    run(root, ["bun", "update", "--latest", "--exact"])
    if (root / "biome.json").is_file():
        titled_svgs(root)
        # The scaffold's config targets the Biome it shipped; the update installs a newer one.
        run(root, ["bun", "x", "biome", "migrate", "--write"])
        run(root, ["bun", "x", "biome", "format", "--write", "."])


def drop_template_comments(root: Path) -> None:
    """`flutter create` writes a 3-line comment into each runner test; HE-COMMENT-LINES refuses it."""
    for name in RUNNER_TESTS:
        path = root / name
        if path.is_file():
            path.write_text(TEMPLATE_COMMENT.sub("", path.read_text()))


def drop_starter_readme(root: Path) -> None:
    """A starter README would fail the first check of the project (HE-LIVING-DOCS)."""
    from doc_checks import starter_data, starter_match

    readme = root / "README.md"
    if readme.is_file() and starter_match(starter_data(), readme.read_text())[0]:
        readme.unlink()


def finish_flutter(root: Path) -> None:
    drop_template_comments(root)
    skill = SOURCE / ".agents/skills/building-flutter-apps/references"
    shutil.copyfile(skill / "analysis_options.yaml", root / "analysis_options.yaml")
    run(root, ["flutter", "pub", "get"])
    lock = yaml.safe_load((root / "pubspec.lock").read_text())
    pubspec = root / "pubspec.yaml"
    pubspec.write_text(pinned_pubspec(pubspec.read_text(), lock))
    run(root, ["flutter", "pub", "get"])
    run(root, ["dart", "run", "build_runner", "build", "--delete-conflicting-outputs"])
    run(root, ["dart", "format", "lib", "test"])


def kept_files(root: Path) -> list[Path]:
    from basic_mode import trivial

    present = sorted(path for path in root.iterdir() if path.name != ".git")
    if not all(
        path.is_file() and not path.is_symlink() and trivial(path) for path in present
    ):
        names = ", ".join(path.name for path in present)
        raise ValueError(
            "--new needs an empty repository, or one with only plain README, "
            f"license and ignore files (no links); it holds {names}"
        )
    return present


def put_back(root: Path, aside: Path) -> None:
    if not aside.is_dir():
        return
    for kept in sorted(aside.iterdir()):
        target = root / kept.name
        if kept.name in MERGED and target.is_file():
            lines = target.read_bytes().splitlines()
            extra = [
                line
                for line in kept.read_bytes().splitlines()
                if line.strip() and line not in lines
            ]
            kept.write_bytes(b"\n".join([*lines, *extra]) + b"\n")
        shutil.move(kept, target)
    aside.rmdir()


def restore_stopped_run(root: Path, aside: Path) -> None:
    if not aside.is_dir():
        return
    for kept in sorted(aside.iterdir()):
        target = root / kept.name
        if not (target.exists() or target.is_symlink()):
            shutil.move(kept, target)
    if waiting := sorted(path.name for path in aside.iterdir()):
        raise ValueError(
            f"A stopped --new run left {', '.join(waiting)} in {aside}, and the "
            "repository holds a file of the same name. Keep the copy you want, "
            "remove the other, then rerun."
        )
    aside.rmdir()


def create(root: Path, stack: str) -> None:
    if not (root / ".git").exists():
        raise ValueError(f"--new must run at the Git repository root, not {root}")
    git_folder = subprocess.check_output(
        ["git", "rev-parse", "--absolute-git-dir"], cwd=root, text=True
    )
    aside = Path(git_folder.strip()) / ASIDE
    restore_stopped_run(root, aside)
    kept = kept_files(root)
    if kept:
        aside.mkdir()
    for path in kept:
        shutil.move(path, aside / path.name)
    try:
        build(root, stack)
        if any(path.stem.lower() == "readme" for path in kept):
            (root / "README.md").unlink(missing_ok=True)
        else:
            drop_starter_readme(root)
    finally:
        put_back(root, aside)
    run(root, ["git", "add", "--all"])
    if SCAFFOLDS[stack][0] == "bun":
        run(root, ["git", "add", "--force", "--", "bunfig.toml"])
    run(root, ["git", "commit", "--quiet", "-m", f"Create the {stack} project"])


def build(root: Path, stack: str) -> None:
    command = SCAFFOLDS[stack]
    if command[0] == "bun":
        scaffold_web(root, command)
    else:
        run(root, command)
    for name in REMOVED.get(stack, []):
        (root / name).unlink()
    for name in REPLACED_SCREEN.get(stack, []):
        (root / name).unlink(missing_ok=True)
    copy_starter(root, stack)
    add_early_shell(root, stack)
    if stack == "flutter":
        finish_flutter(root)
    elif stack == "python":
        run(
            root,
            [
                "uv",
                "add",
                "--quiet",
                "--dev",
                "--bounds",
                "exact",
                "--no-sync",
                "pytest",
            ],
        )
        run(root, ["uv", "lock", "--quiet"])
    else:
        finish_web(root)
    for command in GENERATED.get(stack, []):
        run(root, command)
