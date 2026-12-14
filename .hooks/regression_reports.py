"""HEAD test-report proof and pre-fix red-run verdict parsing across Python, Bun, Dart, and Swift (#1106)."""

import json
import xml.etree.ElementTree as ET
from pathlib import Path, PurePosixPath

from dart_test_report import dart_event_lines, dart_events
from gate_config import Gate, Group
from regression_commands import _rel_to
from regression_js_dart import _resolve_grouped_title
from reports import junit_root
from shards import shard_folder
from test_boundaries import DART_GROUPS, JS_GROUPS


def _shard_has_file(root: Path, group: Group, part: str, test_path: str) -> bool:
    shard_file = shard_folder(root, part, group) / "shard-files.txt"
    if not shard_file.is_file():
        return False
    assigned = [
        ln.strip()
        for ln in shard_file.read_text(errors="replace").splitlines()
        if ln.strip()
    ]
    if not assigned:
        return False
    pkg_dir, root_res = (root / group["path"]).resolve(), root.resolve()
    base_dir = next(
        (
            cand
            for cand in (pkg_dir, *pkg_dir.parents)
            if cand.is_relative_to(root_res)
            and all((cand / name).is_file() for name in assigned)
        ),
        pkg_dir,
    )
    target = (root / test_path).resolve()
    return any((base_dir / name).resolve() == target for name in assigned)


def _py_mod_match(cn: str, mods: set[str], stem: str, cls_part: str | None) -> bool:
    if cls_part is not None:
        if cn == cls_part:
            return True
        if not cn.endswith(f".{cls_part}"):
            return False
        mod = cn.removesuffix(f".{cls_part}")
        return (
            mod in mods
            or mod == stem
            or any(m.endswith(f".{mod}") or mod.endswith(f".{m}") for m in mods)
        )
    if not cn:
        return True
    if "." not in cn:
        return cn == stem
    return any(
        cn == m or cn.startswith(f"{m}.") or cn.endswith(f".{m}") or f".{m}." in cn
        for m in mods
    )


def _py_junit_proven(xml_root: ET.Element, rel: str, test_path: str, node: str) -> bool:
    cls_part, case_name = node.split("::", 1) if "::" in node else (None, node)
    mods = {
        PurePosixPath(p).with_suffix("").as_posix().replace("/", ".")
        for p in (rel, test_path)
    }
    stem = PurePosixPath(rel).stem
    exact_param = "[" in case_name
    matched: list[ET.Element] = []
    for elem in xml_root.findall(".//testcase"):
        nm = elem.get("name") or ""
        if exact_param:
            if nm != case_name:
                continue
        elif nm != case_name and not nm.startswith(f"{case_name}["):
            continue
        f_attr = (elem.get("file") or "").replace("\\", "/")
        if (
            f_attr
            and f_attr not in {rel, test_path}
            and not test_path.endswith(f"/{f_attr}")
        ):
            continue
        cn = (elem.get("classname") or "").replace("/", ".")
        if not _py_mod_match(cn, mods, stem, cls_part):
            continue
        matched.append(elem)
    return bool(matched) and all(
        c.find("failure") is None
        and c.find("error") is None
        and c.find("skipped") is None
        for c in matched
    )


def _path_matches_attr(attr: str, rel: str, test_path: str) -> bool:
    norm = attr.replace("\\", "/").lstrip("./")
    if not norm:
        return True
    return (
        norm in {rel, test_path}
        or test_path.endswith(f"/{norm}")
        or norm.endswith(f"/{rel}")
    )


def _generic_junit_proven(
    root: Path, group: Group, xml_root: ET.Element, rel: str, test_path: str, node: str
) -> bool:
    leaf = node.rsplit("::", 1)[-1]
    exact = (
        _resolve_grouped_title(root / test_path, leaf, JS_GROUPS)
        if group.get("language") == "javascript"
        else leaf
    )
    pairs: list[tuple[ET.Element, str]] = []
    suites = xml_root.findall(".//testsuite")
    if xml_root.tag == "testsuite":
        suites = [xml_root, *suites]
    for suite in suites:
        sfile = suite.get("file") or ""
        for elem in suite.findall("testcase"):
            pairs.append((elem, elem.get("file") or sfile))
    if not pairs:
        pairs = [(c, c.get("file") or "") for c in xml_root.findall(".//testcase")]
    matched: list[ET.Element] = []
    for elem, f_attr in pairs:
        if not _path_matches_attr(f_attr, rel, test_path):
            continue
        nm = (elem.get("name") or "").strip()
        if nm in {exact, leaf, f"{leaf}()"} or nm.endswith(
            (f" > {leaf}", f" {leaf}", f".{leaf}", f"/{leaf}")
        ):
            matched.append(elem)
    return bool(matched) and all(
        c.find("failure") is None
        and c.find("error") is None
        and c.find("skipped") is None
        for c in matched
    )


def _dart_head_proven(
    root: Path, rep_path: Path, rel: str, test_path: str, node: str
) -> bool:
    try:
        events = dart_events(rep_path)
    except (OSError, ValueError):
        return False
    if (
        not events
        or events[-1].get("type") != "done"
        or events[-1].get("success") is not True
    ):
        return False
    suites = {
        s.get("id"): str(s.get("path") or "")
        for e in events
        if e.get("type") == "suite" and isinstance(s := e.get("suite"), dict)
    }
    tests = {
        t.get("id"): (suites.get(t.get("suiteID"), ""), str(t.get("name") or ""))
        for e in events
        if e.get("type") == "testStart" and isinstance(t := e.get("test"), dict)
    }
    leaf = node.rsplit("::", 1)[-1]
    exact = _resolve_grouped_title(root / test_path, leaf, DART_GROUPS)
    for e in events:
        if (
            e.get("type") != "testDone"
            or e.get("hidden") is not False
            or e.get("skipped") is not False
            or e.get("result") != "success"
        ):
            continue
        sp, name = tests.get(e.get("testID"), ("", ""))
        if not _path_matches_attr(sp, rel, test_path):
            continue
        if name in {exact, leaf} or name.endswith(f" {leaf}"):
            return True
    return False


def _xcode_head_proven(rep_path: Path) -> bool:
    try:
        summary = json.loads(rep_path.read_text())
    except (OSError, ValueError):
        return False
    if not isinstance(summary, dict):
        return False
    passed, failed = summary.get("passedTests"), summary.get("failedTests")
    skipped = summary.get("skippedTests", 0)
    return (
        summary.get("result") == "Passed"
        and type(failed) is int
        and failed == 0
        and type(skipped) is int
        and skipped == 0
        and type(passed) is int
        and passed > 0
    )


def head_test_proven(
    root: Path,
    group: Group,
    gate: Gate,
    test_path: str,
    node: str,
    *,
    since: float | None = None,
) -> bool:
    """True when `gate`'s HEAD report (and shard file list, if sharded) proves `test_path::node` ran and passed."""
    part = gate.get("part")
    rel = _rel_to(test_path, group["path"])
    if (
        isinstance(part, str)
        and part.isdecimal()
        and not _shard_has_file(root, group, part, test_path)
    ):
        return False
    report = gate.get("report")
    tests_rel = report.get("tests") if isinstance(report, dict) else None
    if not isinstance(tests_rel, str) or not tests_rel:
        return True
    candidates = [root / group["path"] / tests_rel]
    if isinstance(part, str) and part.isdecimal():
        candidates.insert(0, shard_folder(root, part, group) / tests_rel)
    rep_path = next((p for p in candidates if p.is_file()), None)
    if rep_path is None:
        return False
    if since is not None and rep_path.stat().st_mtime < since - 1.0:
        return False
    kind = report.get("type", "") if isinstance(report, dict) else ""
    if kind == "dart-tests":
        return _dart_head_proven(root, rep_path, rel, test_path, node)
    if kind == "xcode-tests":
        return _xcode_head_proven(rep_path)
    try:
        xml_root = junit_root(rep_path)
    except (OSError, ValueError, ET.ParseError):
        return False
    if kind == "python-tests" or group.get("language") == "python":
        return _py_junit_proven(xml_root, rel, test_path, node)
    return _generic_junit_proven(root, group, xml_root, rel, test_path, node)


def dart_json_verdict(output: str) -> str | None:
    """Return `'fail'`, `'pass'`, or `None` from Dart `--reporter=json` output."""
    loader_ids: set[int] = set()
    passed = failed = 0
    for event in dart_event_lines(output):
        kind = event.get("type")
        if kind == "testStart" and isinstance(t := event.get("test"), dict):
            if (
                isinstance(tid := t.get("id"), int)
                and t.get("line") is None
                and t.get("root_line") is None
                and not t.get("groupIDs")
                and str(t.get("name") or "").startswith("loading ")
            ):
                loader_ids.add(tid)
        elif kind == "testDone":
            tid = event.get("testID")
            if (
                event.get("hidden")
                or event.get("skipped")
                or (isinstance(tid, int) and tid in loader_ids)
            ):
                continue
            result = event.get("result")
            passed += int(result == "success")
            failed += int(result in {"failure", "error"})
    return "fail" if failed > 0 else ("pass" if passed > 0 else None)


def judge_xcode_summary(
    summary_text: str, path: str, name: str, pre_fix: str
) -> str | None:
    short = pre_fix[:12]
    try:
        summary = json.loads(summary_text)
    except json.JSONDecodeError:
        summary = None
    if isinstance(summary, dict):
        passed, failed = summary.get("passedTests"), summary.get("failedTests")
        if type(failed) is int and failed > 0:
            return None
        if type(passed) is int and passed > 0 and failed == 0:
            return (
                f"`{path}::{name}` passes on the code before the fix at "
                f"`{short}`; it does not reproduce the bug."
            )
    return (
        f"`{path}::{name}` did not run and fail on the pre-fix tree at "
        f"`{short}`: no completed test verdict in Xcode result bundle"
    )


def _passed_output(lang: str | None, output: str) -> bool:
    padded = output + "\n"
    low = output.lower()
    if lang == "javascript":
        return " pass\n" in padded and " 0 pass\n" not in padded
    if lang == "swift":
        return "✔ test " in low or ("test case " in low and " passed" in low)
    return False


def _failed_output(lang: str | None, output: str) -> bool:
    padded = output + "\n"
    low = output.lower()
    if lang == "javascript":
        return "(fail) " in output or (
            " fail\n" in padded and " 0 fail\n" not in padded
        )
    if lang == "swift":
        return "✘ test " in low or ("test case " in low and " failed" in low)
    return False


def judge_outcome(
    lang: str | None,
    returncode: int,
    output: str,
    path: str,
    name: str,
    pre_fix: str,
) -> str | None:
    """Return None when the test ran and failed; else the refusal explaining pass or incomplete run."""
    short = pre_fix[:12]
    if lang == "dart":
        verdict = dart_json_verdict(output)
        if verdict == "fail":
            return None
        if verdict == "pass":
            return (
                f"`{path}::{name}` passes on the code before the fix at "
                f"`{short}`; it does not reproduce the bug."
            )
    elif returncode == 0 and _passed_output(lang, output):
        return (
            f"`{path}::{name}` passes on the code before the fix at "
            f"`{short}`; it does not reproduce the bug."
        )
    elif returncode != 0 and _failed_output(lang, output):
        return None
    tail = " ".join(output.strip().splitlines()[-3:])[:200]
    return (
        f"`{path}::{name}` did not run and fail on the pre-fix tree at "
        f"`{short}` (exit {returncode}): {tail}"
    )


def judge_junit(
    junit_path: Path,
    returncode: int,
    output: str,
    path: str,
    name: str,
    pre_fix: str,
) -> str | None:
    short = pre_fix[:12]
    try:
        xml_root = junit_root(junit_path)
    except (OSError, ValueError, ET.ParseError):
        xml_root = None
    if xml_root is not None:
        cases = xml_root.findall(".//testcase")
        failed = sum(1 for case in cases if case.find("failure") is not None)
        errored = sum(1 for case in cases if case.find("error") is not None)
        skipped = sum(1 for case in cases if case.find("skipped") is not None)
        if failed > 0 and returncode == 1:
            return None
        if (
            len(cases) > 0
            and failed == 0
            and errored == 0
            and skipped == 0
            and returncode == 0
        ):
            return (
                f"`{path}::{name}` passes on the code before the fix at "
                f"`{short}`; it does not reproduce the bug."
            )
    tail = " ".join(output.strip().splitlines()[-3:])[:200]
    return (
        f"`{path}::{name}` did not run and fail on the pre-fix tree at "
        f"`{short}` (exit {returncode}): {tail}"
    )
