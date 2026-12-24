"""The start files that a `hook-work` run puts on `PYTHONPATH`: each is written as `sitecustomize.py` into its own folder and chains to the one it hides."""

import os
import shutil
from pathlib import Path

_CHAIN = """def _chain():
    here = __file__.rsplit("/", 1)[0]
    for entry in sys.path:
        if not entry or entry.rstrip("/") == here:
            continue
        path = entry + "/sitecustomize.py"
        try:
            with open(path) as handle:
                source = handle.read()
        except OSError:
            continue
        exec(compile(source, path, "exec"), {"__name__": "sitecustomize", "__file__": path})
        return"""
COUNTER = (
    """import sys

_names = set()
_opened = []
_state = {
    "calls": 0, "opens": 0, "sampler_reads": 0, "sampler_scans": 0,
    "starts": 0, "git": 0, "regex": 0, "gates": 0,
}
_live = [True]
_code_name = "co_qualname" if hasattr(sys._getframe().f_code, "co_qualname") else "co_name"
_functions = {}
_sampler_name = "resident_by_session"
_sampler_file = "/gate_memory.py"


"""
    + _CHAIN
    + """


def _program(event, args):
    if event == "subprocess.Popen":
        command = args[1]
        return command if isinstance(command, str) else command[0]
    return args[0]


def _sampler_read(path):
    if isinstance(path, bytes):
        path = bytes.decode(path, "utf-8", "surrogateescape")
    if not isinstance(path, str) or not path.endswith("/stat"):
        return False
    root, _, pid = path[:-5].rpartition("/")
    if root != "/proc" or not pid.isascii() or not pid.isdecimal():
        return False
    frame = sys._getframe().f_back.f_back
    while frame is not None:
        code = frame.f_code
        if code.co_name == _sampler_name and code.co_filename.endswith(_sampler_file):
            return True
        frame = frame.f_back
    return False


def _audit(event, args):
    if not _live[0]:
        return
    if event == "import":
        _names.add(args[0])
    elif event == "open":
        if args and _sampler_read(args[0]):
            _state["sampler_reads"] += 1
            return
        _state["opens"] += 1
        if args and isinstance(args[0], (str, bytes)):
            writing = len(args) > 2 and bool(args[2] & (_posix.O_WRONLY | _posix.O_RDWR))
            name = args[0]
            if writing and args[1] is None and isinstance(name, str):
                frame = sys._getframe().f_back
                if frame and frame.f_code.co_name == "_get_default_tempdir" and frame.f_globals.get("__name__") == "tempfile":
                    name = name.rsplit("/", 1)[0] + "/<probe>"
            _opened.append((name, writing))
        else:
            _opened.append(None)
    elif event in ("subprocess.Popen", "os.system", "os.posix_spawn", "os.exec"):
        _state["starts"] += 1
        if str(_program(event, args)).split(" ")[0].rsplit("/", 1)[-1] == "git":
            _state["git"] += 1
        if event == "os.exec":
            _flush(False)
            _reset()
    elif event.startswith("_thread.start"):
        threading = sys.modules.get("threading")
        if threading is not None:
            threading.setprofile(_profile)


def _profile(frame, event, argument):
    if event != "call" and event != "c_call":
        return
    code = frame.f_code
    if code.co_filename.startswith("<frozen importlib"):
        return
    _state["calls"] += 1
    if code.co_filename != __file__:
        callee = argument.__qualname__ if event == "c_call" else ""
        of_file = _functions.get(code.co_filename)
        if of_file is None:
            of_file = _functions[code.co_filename] = {}
        name = getattr(code, _code_name)
        of_function = of_file.get(name)
        if of_function is None:
            of_function = of_file[name] = {}
        of_function[callee] = of_function.get(callee, 0) + 1
    if code.co_name == "compile" and code.co_filename.endswith("_compiler.py"):
        _state["regex"] += 1
    elif event == "call":
        if code.co_name == "run_gate" and code.co_filename.endswith("/gate_runner.py"):
            _state["gates"] += 1
        elif code.co_name == _sampler_name and code.co_filename.endswith(_sampler_file):
            _state["sampler_scans"] += 1


def _hex(text):
    return str.encode(text, "utf-8", "surrogatepass").hex()


def _reset():
    _functions.clear()
    _names.clear()
    _opened.clear()
    for key in _state:
        _state[key] = 0
    _live[0] = True


def _flush(last=True):
    _live[0] = False
    posix = sys.modules["posix"]
    path = posix.environ[b"HOOK_WORK_OUT"].decode() + "/" + str(posix.getpid())
    line = "%d %d %d %d %d %d %d %d %d\\n" % (
        _state["calls"], len(_names), _state["opens"], _state["sampler_reads"], _state["sampler_scans"],
        _state["starts"], _state["git"], _state["regex"], _state["gates"],
    )
    with open(path, "a") as out:
        out.write(line)
        for opened in _opened:
            if opened is None:
                out.write("unnamed\\n")
            else:
                name, writing = opened
                if isinstance(name, bytes):
                    kind, raw = "b", bytes.hex(name)
                else:
                    kind, raw = "s", str.encode(name, "utf-8", "surrogatepass").hex()
                out.write(f"{kind} {int(writing)} {raw}\\n")
        for filename, of_file in list(_functions.items()):
            for name, of_function in list(of_file.items()):
                for callee, number in list(of_function.items()):
                    out.write(f"f {number} {_hex(filename)} {_hex(name)} {_hex(callee)}\\n")
    if last:
        posix.unlink(path + ".live")


_chain()
_posix = sys.modules["posix"]
if b"HOOK_WORK_OUT" in _posix.environ:
    open(_posix.environ[b"HOOK_WORK_OUT"].decode() + "/" + str(_posix.getpid()) + ".live", "w").close()
    import atexit

    atexit.register(_flush)
    del sys.modules["atexit"]
    del atexit
    sys.addaudithook(_audit)
    sys.setprofile(_profile)
"""
)


def timed_environment(
    env: dict[str, str], timer: Path, out: Path, roots: tuple[str, ...]
) -> dict[str, str]:
    """A timed run's environment: the timer writes into the empty folder `out` the CPU of each process whose script lies in one of `roots`."""
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir()
    path = [str(timer), *filter(None, [env.get("PYTHONPATH")])]
    return {
        **env,
        "PYTHONPATH": os.pathsep.join(path),
        "HOOK_WORK_CPU": str(out),
        "HOOK_WORK_ROOTS": os.pathsep.join(roots),
    }


def hook_cpu(out: Path) -> float | None:
    """The CPU in ms of the hook's own processes in one timed run, or None when none wrote it."""
    written = [path.read_text() for path in out.iterdir()]
    used = [float(text) for text in written if text]
    return sum(used) if used else None


TIMER = (
    """import sys


"""
    + _CHAIN
    + """


def _own(script, roots):
    for root in roots:
        if script.startswith(root + "/"):
            folder = script.rsplit("/", 1)[0]
            while folder != root:
                if _posix.access(folder + "/pyvenv.cfg", 0):
                    return False
                folder = folder.rsplit("/", 1)[0]
            return True
    return False


def _write():
    used = time.process_time()
    script = sys.argv[0] if sys.argv else ""
    if script in ("", "-c", "-m"):
        return
    script = os.path.realpath(os.path.join(_start, script))
    if os.path.isfile(script) and _own(script, _roots):
        with open(f"{_out}/{os.getpid()}", "w") as out:
            out.write(repr(used * 1000))


def _writing(replace):
    def run(*args):
        _write()
        return replace(*args)

    return run


_chain()
_posix = sys.modules["posix"]
if b"HOOK_WORK_CPU" in _posix.environ:
    import atexit
    import os
    import time

    _start = os.getcwd()
    _out = os.environ["HOOK_WORK_CPU"]
    _roots = os.environ["HOOK_WORK_ROOTS"].split(os.pathsep)
    os.execv = _writing(os.execv)
    os.execve = _writing(os.execve)
    atexit.register(_write)
"""
)

RECORDER = (
    """import sys


"""
    + _CHAIN
    + """


_chain()
_posix = sys.modules["posix"]
if b"HOOK_WORK_REPLAY" in _posix.environ and hasattr(sys, "monitoring"):
    import importlib.util
    import os

    _folder = os.environ["HOOK_WORK_MODULE"].rsplit("/", 1)[0]
    for _name in ("hook_work_rules", "hook_work_replay"):
        _spec = importlib.util.spec_from_file_location(_name, f"{_folder}/{_name}.py")
        _module = importlib.util.module_from_spec(_spec)
        sys.modules[_name] = _module
        _spec.loader.exec_module(_module)
    _module.start(os.environ["HOOK_WORK_REPLAY"])
"""
)


def write_start_files(scratch: Path, counter: str) -> None:
    """Each start file as the `sitecustomize.py` of its own folder in `scratch`."""
    for folder, text in {
        "counter": counter,
        "timer": TIMER,
        "recorder": RECORDER,
    }.items():
        (scratch / folder).mkdir()
        (scratch / folder / "sitecustomize.py").write_text(text)
