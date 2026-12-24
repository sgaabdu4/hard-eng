"""The restart through uv, which loads PyYAML for a Python that has none, needs no network when uv's cache holds PyYAML."""

import functools
import importlib.util
import os
import shlex
import shutil
import signal
import subprocess
import sys
import threading
import zipfile
from collections.abc import Generator
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import override

import bun_reach
import pytest
import tool_setup
from conftest import SOURCE

THIS_PYTHON = f"{sys.implementation.cache_tag}{sys.abiflags}"
PROGRAM = (
    "import sys\n"
    f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
    "import tool_setup\n"
    "tool_setup.ensure_python_runtime()\n"
    "import yaml\n"
    "print(yaml.VERSION)\n"
)


class StaleAtOnce(SimpleHTTPRequestHandler):
    @override
    def end_headers(self) -> None:
        self.send_header("Cache-Control", "max-age=0, must-revalidate")
        super().end_headers()


def stay_quiet(handler: StaleAtOnce, format: str, *arguments: object) -> None:
    del handler, format, arguments


class Index:
    """A package index on this machine whose answers are stale at once."""

    def __init__(self, folder: Path) -> None:
        self.folder = folder / "simple/pyyaml"
        self.folder.mkdir(parents=True)
        handler = functools.partial(StaleAtOnce, directory=str(folder))
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
        self.url = f"http://127.0.0.1:{self.server.server_address[1]}/simple"
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def publish(self, version: str, built_for: str = THIS_PYTHON) -> None:
        info = f"pyyaml-{version}.dist-info"
        with zipfile.ZipFile(
            self.folder / f"pyyaml-{version}-py3-none-any.whl", "w"
        ) as wheel:
            wheel.writestr("yaml/__init__.py", f"VERSION = '{version}'\n")
            wheel.writestr(f"yaml/_yaml.{built_for}-test.so", "")
            wheel.writestr(
                f"{info}/METADATA",
                f"Metadata-Version: 2.1\nName: pyyaml\nVersion: {version}\n",
            )
            wheel.writestr(
                f"{info}/WHEEL",
                "Wheel-Version: 1.0\nRoot-Is-Purelib: true\nTag: py3-none-any\n",
            )
            wheel.writestr(f"{info}/RECORD", "")
        links = (f'<a href="{w.name}">{w.name}</a>' for w in self.folder.glob("*.whl"))
        (self.folder / "index.html").write_text("\n".join(links))

    def stop(self) -> None:
        self.server.shutdown()
        self.server.server_close()


@pytest.fixture
def index(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Generator[Index]:
    monkeypatch.setattr(StaleAtOnce, "log_message", stay_quiet)
    served = Index(tmp_path / "index")
    yield served
    served.stop()


class Machine:
    """A Python with no PyYAML and a uv cache in the test's own folder."""

    def __init__(self, folder: Path, url: str, cache_setting: str) -> None:
        self.environment = {
            name: value
            for name, value in os.environ.items()
            if not name.startswith("UV_")
            and "proxy" not in name.lower()
            and name not in {"VIRTUAL_ENV", tool_setup.RESTARTED}
        }
        self.environment |= {
            cache_setting: str(folder / "cache"),
            "RUNNER_TEMP": str(folder / "runner"),
            "UV_DEFAULT_INDEX": url,
            "UV_NO_CONFIG": "1",
            "UV_PYTHON_DOWNLOADS": "never",
        }
        bare = folder / "bare"
        subprocess.run(
            [sys.executable, "-m", "venv", "--without-pip", str(bare)], check=True
        )
        self.python = bare / "bin/python"
        self.program = folder / "start.py"
        self.program.write_text(PROGRAM)

    def start(self) -> str:
        return self.run().stdout.strip()

    def run(self) -> subprocess.CompletedProcess[str]:
        done = subprocess.run(
            [str(self.python), str(self.program)],
            cwd=self.program.parent,
            env=self.environment,
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
        assert done.returncode == 0, done.stderr
        return done

    def use_uv(self, folder: Path, script: str = "") -> None:
        """Put another uv file first on PATH: it runs the script line, then the uv of this machine."""
        real = shutil.which("uv")
        assert real
        other = folder / "uv"
        folder.mkdir()
        other.write_text(f'#!/bin/sh\n{script}\nexec {shlex.quote(real)} "$@"\n')
        other.chmod(0o755)
        self.environment["PATH"] = f"{folder}{os.pathsep}{self.environment['PATH']}"

    def log_uv(self, folder: Path) -> Path:
        """The file that holds the words of each uv start from now on."""
        starts = folder / "starts"
        starts.write_text("")
        self.use_uv(folder / "logged", f'echo "$*" >> {shlex.quote(str(starts))}')
        return starts

    def refresh_index(self) -> None:
        """Another project's resolution reads the newer index and downloads no wheel."""
        subprocess.run(
            ["uv", "pip", "compile", "--python", str(self.python), "-"],
            input="pyyaml\n",
            cwd=self.program.parent,
            env=self.environment,
            capture_output=True,
            text=True,
            check=True,
            timeout=120,
        )


@pytest.mark.parametrize("cache_setting", ["UV_CACHE_DIR", "XDG_CACHE_HOME"])
def test_a_stale_index_with_no_network_restarts_from_the_cache(
    tmp_path: Path, index: Index, cache_setting: str
) -> None:
    machine = Machine(tmp_path, index.url, cache_setting)
    index.publish("99.0")
    assert machine.start() == "99.0"
    index.publish("99.1")
    machine.refresh_index()
    index.stop()

    assert machine.start() == "99.0"


@pytest.mark.parametrize("cached", ["for another Python", "with no index answer"])
def test_a_cache_without_a_usable_pyyaml_restarts_online(
    tmp_path: Path, index: Index, cached: str
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    other = cached == "for another Python"
    index.publish("99.0", built_for="cpython-00" if other else THIS_PYTHON)
    assert machine.start() == "99.0"
    index.publish("99.1", built_for="cpython-00" if other else THIS_PYTHON)
    if not other:
        for answers in (tmp_path / "cache").glob("simple-v*"):
            shutil.rmtree(answers)
    starts = machine.log_uv(tmp_path)

    assert machine.start() == "99.1"
    [start] = starts.read_text().splitlines()
    assert "--offline" not in start


def test_an_updated_uv_still_starts_from_the_cache(
    tmp_path: Path, index: Index
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    index.publish("99.0")
    assert machine.start() == "99.0"
    machine.use_uv(tmp_path / "upgraded")
    index.stop()

    assert machine.start() == "99.0"


def test_a_release_cached_from_pypi_is_named_in_the_offline_restart(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    for name in ("UV_DEFAULT_INDEX", "UV_INDEX_URL", "UV_NO_CACHE"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("UV_CACHE_DIR", str(tmp_path))
    monkeypatch.setenv("RUNNER_TEMP", str(tmp_path / "runner"))
    # Windows has no `sys.abiflags` before Python 3.14.
    monkeypatch.delattr(sys, "abiflags")
    link = tmp_path / "wheels-v6/pypi/pyyaml/6.0.2-5737bf564299ebe7"
    link.parent.mkdir(parents=True)
    archive = tmp_path / "archive-v0/wheel/yaml"
    archive.mkdir(parents=True)
    (archive / f"_yaml.{THIS_PYTHON}-darwin.so").touch()
    link.symlink_to(archive.parent)
    (tmp_path / "simple-v24/pypi").mkdir(parents=True)
    (tmp_path / "simple-v24/pypi/pyyaml.rkyv").touch()

    def no_spec(name: str) -> None:
        return None

    started: list[list[str]] = []
    monkeypatch.setattr(importlib.util, "find_spec", no_spec)
    monkeypatch.setattr(os, "environ", os.environ.copy())

    def offline(words: list[str], _restarted: str) -> None:
        started.append(words)

    def online(_program: str, words: list[str]) -> None:
        del words

    monkeypatch.setattr(bun_reach, "restart_if_it_starts", offline)
    monkeypatch.setattr(os, "execvp", online)

    tool_setup.ensure_python_runtime()

    [words] = started
    assert "--offline" in words
    assert words[words.index("--with") + 1] == "pyyaml==6.0.2"


def as_from_pypi(cache: Path) -> None:
    """File the local index's answers where uv files those of PyPI, the index it uses with no setting."""
    for bucket in (*cache.glob("wheels-v*"), *cache.glob("simple-v*")):
        (index,) = (bucket / "index").iterdir()
        links = [path for path in index.rglob("*") if path.is_symlink()]
        stored = {path.relative_to(index): path.resolve() for path in links}
        index.rename(bucket / "pypi")
        for name, target in stored.items():
            link = bucket / "pypi" / name
            link.unlink()
            link.symlink_to(target)


@pytest.mark.parametrize(
    "setting", ["a default index of the project", "an index-url", "another uv's cache"]
)
def test_an_offline_start_that_fails_restarts_online(
    tmp_path: Path, index: Index, setting: str
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    index.publish("99.0")
    assert machine.start() == "99.0"
    if setting == "another uv's cache":
        for bucket in (tmp_path / "cache").glob("wheels-v*"):
            bucket.rename(bucket.with_name("wheels-v1"))
        assert machine.start() == "99.0"
        return
    as_from_pypi(tmp_path / "cache")
    own = Index(tmp_path / "own-index")
    own.publish("98.0")
    del machine.environment["UV_DEFAULT_INDEX"], machine.environment["UV_NO_CONFIG"]
    machine.environment["XDG_CONFIG_HOME"] = str(tmp_path / "config")
    if setting == "an index-url":
        (tmp_path / "uv.toml").write_text(f'index-url = "{own.url}"\n')
    else:
        (tmp_path / "pyproject.toml").write_text(
            '[project]\nname = "x"\nversion = "1"\n'
            f'[[tool.uv.index]]\nname = "own"\nurl = "{own.url}"\ndefault = true\n'
        )
    starts = machine.log_uv(tmp_path)
    try:
        assert machine.start() == "98.0"
        starts.write_text("")
        assert machine.run().stderr == ""
        [start] = starts.read_text().splitlines()
        assert "--offline" not in start

        settings = next(
            path
            for path in (tmp_path / "uv.toml", tmp_path / "pyproject.toml")
            if path.exists()
        )
        settings.write_text(settings.read_text() + "# changed\n")
        starts.write_text("")
        assert machine.start() == "98.0"
        assert starts.read_text().startswith("run --offline ")
    finally:
        own.stop()


def test_a_program_that_fails_after_an_offline_start_runs_once(
    tmp_path: Path, index: Index
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    index.publish("99.0")
    assert machine.start() == "99.0"
    index.stop()
    runs = tmp_path / "runs"
    machine.program.write_text(
        PROGRAM
        + f"with open({str(runs)!r}, 'a') as out:\n    out.write('run\\n')\n"
        + "raise SystemExit(3)\n"
    )

    done = subprocess.run(
        [str(machine.python), str(machine.program)],
        cwd=tmp_path,
        env=machine.environment,
        capture_output=True,
        text=True,
        check=False,
        timeout=120,
    )

    assert (done.returncode, done.stdout.strip()) == (3, "99.0"), done.stderr
    assert runs.read_text() == "run\n"


def test_a_restart_from_the_cache_starts_uv_once(tmp_path: Path, index: Index) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    starts = machine.log_uv(tmp_path)
    index.publish("99.0")
    assert machine.start() == "99.0"
    index.stop()
    starts.write_text("")

    assert machine.start() == "99.0"
    [start] = starts.read_text().splitlines()
    assert start.startswith("run --offline ")


def test_an_offline_start_is_tried_again_once_the_index_answer_is_new(
    tmp_path: Path, index: Index
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    index.publish("99.0")
    assert machine.start() == "99.0"
    cache = Path(machine.environment["UV_CACHE_DIR"])
    for answers in cache.glob("simple-v*"):
        answers.rename(answers.with_name("simple-v1"))
    assert machine.start() == "99.0"
    index.stop()

    assert machine.start() == "99.0"


def test_a_settings_file_that_cannot_be_read_stops_no_start(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import bun_reach

    monkeypatch.setenv("XDG_CONFIG_HOME", "/" + "x" * 5000)
    assert bun_reach.offline_guess("pyyaml==99.0", ())


def test_the_restarted_program_keeps_an_inherited_file_descriptor(
    tmp_path: Path, index: Index
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    index.publish("99.0")
    assert machine.start() == "99.0"
    index.stop()
    machine.program.write_text(
        PROGRAM + "import os\nprint(os.read(int(sys.argv[1]), 9))\n"
    )
    reading, writing = os.pipe()
    os.write(writing, b"kept")
    os.close(writing)

    try:
        done = subprocess.run(
            [str(machine.python), str(machine.program), str(reading)],
            cwd=tmp_path,
            env=machine.environment,
            pass_fds=(reading,),
            capture_output=True,
            text=True,
            check=False,
            timeout=120,
        )
    finally:
        os.close(reading)

    assert done.stdout.split() == ["99.0", "b'kept'"], done.stderr


@pytest.mark.parametrize("name", ["SIGTERM", "SIGQUIT", "SIGUSR1", "SIGUSR2"])
def test_a_signal_to_the_first_start_reaches_the_restarted_program(
    tmp_path: Path, index: Index, name: str
) -> None:
    machine = Machine(tmp_path, index.url, "UV_CACHE_DIR")
    index.publish("99.0")
    assert machine.start() == "99.0"
    index.stop()
    machine.program.write_text(
        PROGRAM.replace("print(yaml.VERSION)\n", "")
        + "import os, signal, time\n"
        # The signal can come while the print of `ready` still ends, and a second print inside it fails.
        + "def stop(*_):\n    os.write(1, b'stopped\\n')\n    raise SystemExit(7)\n"
        + f"signal.signal(signal.{name}, stop)\n"
        + "print('ready', flush=True)\ntime.sleep(60)\n"
    )

    with subprocess.Popen(
        [str(machine.python), str(machine.program)],
        cwd=tmp_path,
        env=machine.environment,
        stdout=subprocess.PIPE,
        text=True,
    ) as running:
        assert running.stdout
        assert running.stdout.readline() == "ready\n"
        running.send_signal(getattr(signal, name))
        output, _ = running.communicate(timeout=60)

    assert (running.returncode, output) == (7, "stopped\n")
