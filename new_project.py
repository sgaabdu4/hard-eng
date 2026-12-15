"""Create a new project from its stack's official scaffold plus Hard Eng's starter files."""

import json
import os
import re
import shlex
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

import yaml
from tool_setup import RELEASE_AGE_SECONDS

SOURCE = Path(__file__).resolve().parent
SCAFFOLDS = {
    "flutter": ["flutter", "create", "--empty", "--project-name", "app", "."],
    # uv 0.12 builds apps as packages; the starter needs a root main.py on the test path.
    "python": ["uv", "init", "--quiet", "--app", "--no-package"],
}
WEB_SCAFFOLDS = {
    "nextjs": [
        *("create-next-app@16.4.0", ".", "--ts", "--app", "--use-bun"),
        *("--biome", "--tailwind", "--no-src-dir", "--import-alias", "@/*"),
        *("--disable-git", "--no-agent-feedback", "--skip-install", "--yes"),
    ],
    "opennext": [
        "create-cloudflare@2.73.3",
        ".",
        "--template=github:opennextjs/opennextjs-cloudflare/create-cloudflare/next#adb4f68c7c957be53412fba0c1d8266e81b27d28",
        *("--no-deploy", "--no-git", "--no-agents", "--no-auto-update"),
    ],
    "vite": ["create-vite@9.2.1", ".", "--template", "react-ts"],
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
GENERATED = {"opennext": [["bun", "run", "cf-typegen"]]}
BUN_RELEASE = re.compile(
    r"([0-9]+)\.([0-9]+)\.([0-9]+)(-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?"
)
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


def bun_launcher(root: Path) -> tuple[str, str]:
    directory = root.absolute()
    path = os.pathsep.join(str(directory / part) for part in os.get_exec_path())
    launcher = shutil.which("bun", path=path)
    if launcher is None:
        raise FileNotFoundError(
            "Bun was not found on PATH. Web setup needs Bun 1.3.0 or later."
        )
    version = subprocess.check_output(
        [launcher, "--version"], cwd=root, text=True
    ).strip()
    release = BUN_RELEASE.fullmatch(version)
    if release is not None:
        numbers = (int(release[1]), int(release[2]), int(release[3]))
        minimum = (1, 3, 0)
        if numbers > minimum or (numbers == minimum and release[4] is None):
            return launcher, version
    raise ValueError(f"Web setup needs Bun 1.3.0 or later. Found Bun {version}.")


def scaffold_web(root: Path, command: list[str]) -> str:
    package, *arguments = command
    name, version = package.rsplit("@", 1)
    launcher, bun_version = bun_launcher(root)
    config = f"[install]\nminimumReleaseAge = {RELEASE_AGE_SECONDS}\n"
    with TemporaryDirectory() as folder:
        workspace = Path(folder).resolve()
        config_path = workspace / "bunfig.toml"
        config_path.write_text(config)
        (workspace / "package.json").write_text(
            json.dumps({"private": True, "dependencies": {name: version}})
        )
        run(
            root, [launcher, "install", f"--cwd={workspace}", f"--config={config_path}"]
        )
        env = None
        if name in {"create-vite", "create-cloudflare"}:
            env = os.environ | {"npm_config_user_agent": f"bun/{bun_version}"}
            if name == "create-cloudflare":
                shim = workspace / "bun"
                path = env.get("PATH", os.defpath)
                shim.write_text(
                    '#!/bin/sh\ncase "$1" in\n'
                    f'install|add) set -- "$@" --config={shlex.quote(str(config_path))} ;;\n'
                    f'esac\nPATH={shlex.quote(path)} exec {shlex.quote(launcher)} "$@"\n'
                )
                shim.chmod(0o755)
                try:
                    run(root, [str(shim), "--version"], env=env)
                except PermissionError as error:
                    raise PermissionError(
                        "OpenNext needs an executable temporary directory. "
                        "Set TMPDIR to a directory that allows execution."
                    ) from error
                env["PATH"] = os.pathsep.join((str(workspace), path))
        run(
            root,
            [launcher, str(workspace / "node_modules/.bin" / name), *arguments],
            env=env,
        )
    (root / "bunfig.toml").write_text(config)
    return launcher


def finish_web(root: Path, launcher: str) -> None:
    run(root, [launcher, "update", "--latest", "--exact"])
    if (root / "biome.json").is_file():
        titled_svgs(root)
        # The scaffold's config targets the Biome it shipped; the update installs a newer one.
        run(root, [launcher, "x", "biome", "migrate", "--write"])
        run(root, [launcher, "x", "biome", "format", "--write", "."])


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
    if stack in WEB_SCAFFOLDS:
        run(root, ["git", "add", "--force", "--", "bunfig.toml"])
    run(root, ["git", "commit", "--quiet", "-m", f"Create the {stack} project"])


def build(root: Path, stack: str) -> None:
    launcher = None
    if stack in WEB_SCAFFOLDS:
        launcher = scaffold_web(root, WEB_SCAFFOLDS[stack])
    else:
        run(root, SCAFFOLDS[stack])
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
    elif launcher is not None:
        finish_web(root, launcher)
    for command in GENERATED.get(stack, []):
        run(root, command)
