"""SwiftPM and Xcode single-test command building and pbxproj test-source syncing (#1106)."""

from __future__ import annotations

import os
import re
import shlex
from collections.abc import Callable
from pathlib import Path, PurePosixPath

from gate_config import Gate
from regression_shell import (
    apply_shell_export,
    assign_expanded,
    expand_shell_value,
    is_shell_wrapper,
    split_env_prefix_full,
)
from tool_setup import managed_command

XCODEBUILD_TEST = re.compile(r"\bxcodebuild\b([^;\n]*?)\btest\b")
XCODE_RESULT_FLAG = re.compile(r"\s+-resultBundlePath\s+(?:'[^']*'|\"[^\"]*\"|\S+)")
XCODE_COV_FLAG = re.compile(r"\s+-enableCodeCoverage\s+\S+")
XCODE_WS_FLAG = re.compile(r"(-(?:workspace|project))\s+('[^']*'|\"[^\"]*\"|\S+)")
XCODE_RESULT_BUNDLE = ".hard-eng-red.xcresult"
SPM_TEST_TARGET = re.compile(r"\.testTarget\s*\(")
SPM_NAME = re.compile(r'\bname\s*:\s*"([^"]+)"')
SPM_PATH = re.compile(r'\bpath\s*:\s*"([^"]+)"')


def _pbx_block(isa: str) -> re.Pattern[str]:
    return re.compile(
        rf"([0-9A-Za-z_]{{4,}})\s*(?:/\*[^*]*\*/\s*)?=\s*\{{[^{{}}]*isa\s*=\s*{isa};[^{{}}]*\}}"
    )


PBX_FILE_REF = _pbx_block("PBXFileReference")
PBX_BUILD_FILE = _pbx_block("PBXBuildFile")
PBX_SOURCES = _pbx_block("PBXSourcesBuildPhase")
PBX_GROUP = _pbx_block("PBXGroup")
PBX_SYNC_GROUP = _pbx_block("PBXFileSystemSynchronizedRootGroup")
PBX_TARGET = re.compile(r"\{[^{}]*isa\s*=\s*PBXNativeTarget;[^{}]*\}")
PBX_PATH = re.compile(r'\bpath\s*=\s*(?:"([^"]+)"|([^;}\s]+))')
PBX_FILE_REF_ID = re.compile(r"\bfileRef\s*=\s*([0-9A-Za-z_]{4,})")
PBX_FILES_LIST = re.compile(r"\bfiles\s*=\s*\(([^)]*)\)")
PBX_CHILDREN = re.compile(r"\bchildren\s*=\s*\(([^)]*)\)")
PBX_PHASES_LIST = re.compile(r"\bbuildPhases\s*=\s*\(([^)]*)\)")
PBX_SYNC_LIST = re.compile(r"\bfileSystemSynchronizedGroups\s*=\s*\(([^)]*)\)")
PBX_NAME = re.compile(r'\bname\s*=\s*(?:"([^"]+)"|([^;}\s]+))')
PBX_IDS = re.compile(r"\b([0-9A-Za-z_]{4,})\b")


def _swift_declaring_class(file: Path, test_name: str) -> str | None:
    if not file.is_file():
        return None
    stack: list[tuple[int, str]] = []
    depth = 0
    for line in file.read_text(errors="replace").splitlines():
        stripped = line.strip()
        for kw in ("class ", "struct ", "actor ", "extension "):
            if kw in stripped:
                after = stripped.partition(kw)[2].strip()
                ident = (
                    after.split(":", 1)[0]
                    .split("{", 1)[0]
                    .split("(", 1)[0]
                    .split(" where ", 1)[0]
                    .strip()
                )
                if ident.isidentifier():
                    stack.append((depth, ident))
        if f"func {test_name}(" in stripped or f"func {test_name} (" in stripped:
            return stack[-1][1] if stack else None
        depth += stripped.count("{") - stripped.count("}")
        while stack and depth <= stack[-1][0]:
            stack.pop()
    return None


def _strip_xcode_coverage(tokens: list[str]) -> list[str]:
    out: list[str] = []
    skip = False
    for tok in tokens:
        if skip:
            skip = False
        elif tok in {"-enableCodeCoverage", "-resultBundlePath"}:
            skip = True
        else:
            out.append(tok)
    return out


def _group_parents(text: str) -> tuple[dict[str, str], dict[str, str]]:
    group_path: dict[str, str] = {}
    parent_of: dict[str, str] = {}
    for match in PBX_GROUP.finditer(text):
        gid, block = match.group(1), match.group(0)
        if pm := PBX_PATH.search(block):
            group_path[gid] = (pm.group(1) or pm.group(2) or "").strip("/")
        if ch := PBX_CHILDREN.search(block):
            for cid in PBX_IDS.findall(ch.group(1)):
                parent_of[cid] = gid
    return group_path, parent_of


def _resolved_ref_path(
    fid: str, raw: str, group_path: dict[str, str], parent_of: dict[str, str]
) -> str:
    parts = [raw.strip("/")]
    cur = parent_of.get(fid)
    seen: set[str] = set()
    while cur and cur not in seen:
        seen.add(cur)
        if gp := group_path.get(cur):
            parts.append(gp)
        cur = parent_of.get(cur)
    return "/".join(reversed([p for p in parts if p]))


def _sync_group_ids(
    text: str, rel_test: str, group_path: dict[str, str], parent_of: dict[str, str]
) -> set[str]:
    matched: set[str] = set()
    for match in PBX_SYNC_GROUP.finditer(text):
        path_m = PBX_PATH.search(match.group(0))
        if not path_m:
            continue
        gid = match.group(1)
        raw = path_m.group(1) or path_m.group(2) or ""
        full = _resolved_ref_path(gid, raw, group_path, parent_of)
        if full and (
            rel_test == full
            or rel_test.startswith(f"{full}/")
            or f"/{full}/" in f"/{rel_test}"
        ):
            matched.add(gid)
    return matched


def _pbxproj_target(text: str, rel_test: str) -> str | None:
    wanted = PurePosixPath(rel_test)
    group_path, parent_of = _group_parents(text)
    sync_ids = _sync_group_ids(text, rel_test, group_path, parent_of)
    exact_refs: set[str] = set()
    base_refs: set[str] = set()
    for match in PBX_FILE_REF.finditer(text):
        path_m = PBX_PATH.search(match.group(0))
        if not path_m:
            continue
        fid = match.group(1)
        raw = path_m.group(1) or path_m.group(2) or ""
        full = _resolved_ref_path(fid, raw, group_path, parent_of)
        if full == rel_test or rel_test.endswith(f"/{full}"):
            exact_refs.add(fid)
        elif PurePosixPath(raw).name == wanted.name:
            base_refs.add(fid)
    refs = exact_refs or base_refs
    if not refs and not sync_ids:
        return None
    build_ids = (
        {
            m.group(1)
            for m in PBX_BUILD_FILE.finditer(text)
            if (fr := PBX_FILE_REF_ID.search(m.group(0))) and fr.group(1) in refs
        }
        if refs
        else set()
    )
    phase_ids = (
        {
            m.group(1)
            for m in PBX_SOURCES.finditer(text)
            if (fl := PBX_FILES_LIST.search(m.group(0)))
            and bool(set(PBX_IDS.findall(fl.group(1))) & build_ids)
        }
        if build_ids
        else set()
    )
    fallback: str | None = None
    for match in PBX_TARGET.finditer(text):
        block = match.group(0)
        ph, sg, nm = (
            PBX_PHASES_LIST.search(block),
            PBX_SYNC_LIST.search(block),
            PBX_NAME.search(block),
        )
        if not nm:
            continue
        hit_phase = bool(ph and (set(PBX_IDS.findall(ph.group(1))) & phase_ids))
        hit_sync = bool(sg and (set(PBX_IDS.findall(sg.group(1))) & sync_ids))
        if not (hit_phase or hit_sync):
            continue
        name = nm.group(1) or nm.group(2)
        if "unit-test" in block or "ui-testing" in block:
            return name
        fallback = fallback or name
    return fallback


def _xcode_target_for(root_pkg: Path, work_pkg: Path, rel_test: str) -> str:
    for folder in (work_pkg, root_pkg):
        if not folder.is_dir():
            continue
        for proj in sorted(folder.glob("*.xcodeproj")):
            pbx = proj / "project.pbxproj"
            if pbx.is_file():
                found = _pbxproj_target(pbx.read_text(errors="replace"), rel_test)
                if found:
                    return found
    return PurePosixPath(rel_test).parts[0]


def _remap_xcode_path(
    raw: str, root_pkg: Path, work_pkg: Path, repo_root: Path | None
) -> str:
    cand = (Path(raw) if Path(raw).is_absolute() else root_pkg / raw).resolve()
    pkg_res = root_pkg.resolve()
    if cand.is_relative_to(pkg_res):
        return cand.relative_to(pkg_res).as_posix()
    if repo_root is not None and cand.is_relative_to(repo_root.resolve()):
        rel = cand.relative_to(repo_root.resolve())
        work_root = work_pkg.resolve()
        for _ in root_pkg.resolve().relative_to(repo_root.resolve()).parts:
            work_root = work_root.parent
        return str(work_root / rel)
    return raw


def _xcode_command(
    cmd: list[str],
    selector: str,
    is_shell: Callable[[list[str]], bool],
    segments: Callable[[list[str]], list[list[str]]],
    root_pkg: Path,
    work_pkg: Path,
    repo_root: Path | None,
) -> list[str] | None:
    bundle_args = ["-resultBundlePath", XCODE_RESULT_BUNDLE]
    if is_shell(cmd):
        script = cmd[2]
        for cut in ("; xcrun xcresulttool", "; xcrun xccov"):
            script = script.split(cut, 1)[0]
        script = XCODE_COV_FLAG.sub("", script)
        script = XCODE_RESULT_FLAG.sub("", script)

        def _remap_ws(m: re.Match[str]) -> str:
            flag, raw_tok = m.group(1), m.group(2)
            unq = (
                raw_tok[1:-1] if len(raw_tok) >= 2 and raw_tok[0] in "'\"" else raw_tok
            )
            exp = expand_tool_shell_arg(
                cmd, segments, "xcodebuild", unq, root_pkg, repo_root
            )
            mapped = _remap_xcode_path(exp, root_pkg, work_pkg, repo_root)
            return f"{flag} {shlex.quote(mapped)}" if mapped != unq else m.group(0)

        script = XCODE_WS_FLAG.sub(_remap_ws, script)
        added = f"-resultBundlePath {XCODE_RESULT_BUNDLE} {shlex.quote(selector)}"
        script = XCODEBUILD_TEST.sub(
            lambda m: f"xcodebuild{m.group(1)}test {added}", script, count=1
        )
        return [cmd[0], cmd[1], script, *cmd[3:]]
    cleaned = _strip_xcode_coverage(cmd)
    for i, tok in enumerate(cleaned):
        if tok in {"-workspace", "-project"} and i + 1 < len(cleaned):
            cleaned[i + 1] = _remap_xcode_path(
                cleaned[i + 1], root_pkg, work_pkg, repo_root
            )
    if "test" in cleaned:
        at = cleaned.index("test") + 1
        return [*cleaned[:at], *bundle_args, selector, *cleaned[at:]]
    return None


def _insert_ids_in_blocks(
    text: str,
    block_re: re.Pattern[str],
    list_re: re.Pattern[str],
    owner_map: dict[str, set[str]],
    wanted_ids: set[str],
) -> str:
    out = text
    for owner_id, members in owner_map.items():
        new_ids = [mid for mid in sorted(wanted_ids) if mid in members]
        if not new_ids:
            continue
        for m in block_re.finditer(out):
            if m.group(1) == owner_id and (fl := list_re.search(m.group(0))):
                inserted = "\n" + "".join(f"\t\t\t{mid},\n" for mid in new_ids)
                blk = m.group(0)
                out = (
                    out[: m.start()]
                    + blk[: fl.start(1)]
                    + inserted
                    + blk[fl.start(1) :]
                    + out[m.end() :]
                )
                break
    return out


def _filter_group_block(block: str, allowed_ids: set[str], pre_text: str) -> str:
    ch = PBX_CHILDREN.search(block)
    if not ch:
        return block
    kept = [
        line
        for line in ch.group(1).splitlines(keepends=True)
        if not (ids := PBX_IDS.findall(line))
        or ids[0] in allowed_ids
        or ids[0] in pre_text
    ]
    return block[: ch.start(1)] + "".join(kept) + block[ch.end(1) :]


def _group_sync_plan(
    head_text: str, pre_text: str, file_refs: set[str]
) -> tuple[dict[str, str], dict[str, set[str]]]:
    head_groups = {
        m.group(1): (m.group(0), set(PBX_IDS.findall(ch.group(1))))
        for m in PBX_GROUP.finditer(head_text)
        if (ch := PBX_CHILDREN.search(m.group(0)))
    }
    pre_group_ids = {m.group(1) for m in PBX_GROUP.finditer(pre_text)}
    new_groups: dict[str, str] = {}
    parent_adds: dict[str, set[str]] = {}
    frontier = set(file_refs)
    while frontier:
        next_frontier: set[str] = set()
        for gid, (block, children) in head_groups.items():
            hit = frontier & children
            if not hit:
                continue
            if gid in pre_group_ids:
                parent_adds.setdefault(gid, set()).update(hit)
            elif gid not in new_groups:
                new_groups[gid] = block
                next_frontier.add(gid)
        frontier = next_frontier
    allowed = file_refs | set(new_groups)
    filtered = {
        gid: _filter_group_block(block, allowed, pre_text)
        for gid, block in new_groups.items()
    }
    return filtered, parent_adds


def _insert_pbx_entries(
    pre_text: str,
    file_refs: dict[str, str],
    build_lines: dict[str, str],
    phase_builds: dict[str, set[str]],
    new_groups: dict[str, str],
    parent_adds: dict[str, set[str]],
) -> str:
    out = pre_text
    for marker, entries in (
        ("/* End PBXFileReference section */", file_refs),
        ("/* End PBXBuildFile section */", build_lines),
        ("/* End PBXGroup section */", new_groups),
    ):
        if entries and marker in out:
            out = out.replace(
                marker, "".join(f"\t\t{ln}\n" for ln in entries.values()) + marker, 1
            )
    out = _insert_ids_in_blocks(
        out, PBX_SOURCES, PBX_FILES_LIST, phase_builds, set(build_lines)
    )
    return _insert_ids_in_blocks(
        out, PBX_GROUP, PBX_CHILDREN, parent_adds, set(file_refs) | set(new_groups)
    )


def _sync_one_pbxproj(
    head_text: str, pre_text: str, rel_swifts: set[str]
) -> str | None:
    test_phases = {
        pid
        for m in PBX_TARGET.finditer(head_text)
        if ("unit-test" in m.group(0) or "ui-testing" in m.group(0))
        and (ph := PBX_PHASES_LIST.search(m.group(0)))
        for pid in PBX_IDS.findall(ph.group(1))
    }
    phase_builds = {
        m.group(1): set(PBX_IDS.findall(fl.group(1)))
        for m in PBX_SOURCES.finditer(head_text)
        if m.group(1) in test_phases and (fl := PBX_FILES_LIST.search(m.group(0)))
    }
    group_path, parent_of = _group_parents(head_text)
    file_refs: dict[str, str] = {}
    for m in PBX_FILE_REF.finditer(head_text):
        fid = m.group(1)
        if fid in pre_text or not (pm := PBX_PATH.search(m.group(0))):
            continue
        raw = pm.group(1) or pm.group(2) or ""
        full = _resolved_ref_path(fid, raw, group_path, parent_of)
        if any(
            s in {full, raw} or s.endswith((f"/{full}", f"/{raw}")) for s in rel_swifts
        ):
            file_refs[fid] = m.group(0)
    build_lines = {
        m.group(1): m.group(0)
        for m in PBX_BUILD_FILE.finditer(head_text)
        if m.group(1) not in pre_text
        and (fr := PBX_FILE_REF_ID.search(m.group(0)))
        and fr.group(1) in file_refs
    }
    if not build_lines:
        return None
    new_groups, parent_adds = _group_sync_plan(head_text, pre_text, set(file_refs))
    return _insert_pbx_entries(
        pre_text, file_refs, build_lines, phase_builds, new_groups, parent_adds
    )


def _safe_pbx_file(tree_res: Path, pbx: Path) -> bool:
    if pbx.is_symlink():
        return False
    cur = pbx.parent
    while cur != tree_res and cur != cur.parent:
        if cur.is_symlink():
            return False
        cur = cur.parent
    try:
        return pbx.resolve().is_relative_to(tree_res)
    except OSError:
        return False


def sync_xcode_test_sources(
    root: Path, tree: Path, overlaid: set[str], all_fixed: set[str]
) -> None:
    """Carry newly added test-target Swift source entries and ancestor PBXGroups from HEAD's pbxproj into the pre-fix tree."""
    swifts = {p for p in overlaid if p.endswith(".swift") and p not in all_fixed}
    if not swifts:
        return
    root_res, tree_res = root.resolve(), tree.resolve()
    for pbx in sorted(tree_res.rglob("*.xcodeproj/project.pbxproj")):
        if not _safe_pbx_file(tree_res, pbx):
            continue
        rel_pbx = pbx.relative_to(tree_res).as_posix()
        head_pbx = root_res / rel_pbx
        if (
            rel_pbx in all_fixed
            or not head_pbx.is_file()
            or not _safe_pbx_file(root_res, head_pbx)
        ):
            continue
        pkg_rel = pbx.parent.parent.relative_to(tree_res).as_posix()
        local = {
            s if pkg_rel == "." else s.removeprefix(f"{pkg_rel}/")
            for s in swifts
            if pkg_rel == "." or s.startswith(f"{pkg_rel}/")
        }
        updated = _sync_one_pbxproj(
            head_pbx.read_text(errors="replace"), pbx.read_text(errors="replace"), local
        )
        if updated is not None:
            pbx.write_text(updated)


def _balanced_call_body(text: str, open_pos: int) -> str:
    depth, i, n = 1, open_pos, len(text)
    while i < n and depth > 0:
        ch = text[i]
        if ch == '"':
            i += 1
            while i < n and text[i] != '"':
                i += 2 if text[i] == "\\" else 1
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return text[open_pos:i]
        i += 1
    return text[open_pos:]


def _swift_package_target(root_pkg: Path, work_pkg: Path, rel_test: str) -> str | None:
    best: tuple[int, str] | None = None
    for folder in (work_pkg, root_pkg):
        manifest = folder / "Package.swift"
        if not manifest.is_file():
            continue
        text = manifest.read_text(errors="replace")
        for match in SPM_TEST_TARGET.finditer(text):
            body = _balanced_call_body(text, match.end())
            nm = SPM_NAME.search(body)
            if not nm:
                continue
            target = nm.group(1)
            pm = SPM_PATH.search(body)
            base = (pm.group(1) if pm else f"Tests/{target}").strip("/")
            if rel_test == base or rel_test.startswith(f"{base}/"):
                cand = (len(base), target)
                if best is None or cand > best:
                    best = cand
        if best is not None:
            return best[1]
    parts = PurePosixPath(rel_test).parts
    return parts[1] if len(parts) >= 3 and parts[0] == "Tests" else None


def _swift_package_path(seg: list[str]) -> str | None:
    for i, tok in enumerate(seg):
        if tok == "--package-path" and i + 1 < len(seg):
            return seg[i + 1]
        if tok.startswith("--package-path="):
            return tok.partition("=")[2]
    return None


def prepare_swiftpm(root_pkg: Path, work_pkg: Path, pkg_arg: str | None) -> None:
    """Reuse provisioned SwiftPM checkouts and workspace state offline in `work_pkg`."""
    import shutil

    src = root_pkg / pkg_arg if pkg_arg else root_pkg
    dst = work_pkg / pkg_arg if pkg_arg else work_pkg
    if src.resolve() == dst.resolve():
        return
    src_build = src / ".build"
    dst_build = dst / ".build"
    if (src_build / "checkouts").is_dir():
        dst_build.mkdir(parents=True, exist_ok=True)
        for sub in ("checkouts", "repositories"):
            s_dir, d_dir = src_build / sub, dst_build / sub
            if s_dir.is_dir() and not d_dir.exists():
                shutil.copytree(s_dir, d_dir, symlinks=True)
        ws = src_build / "workspace-state.json"
        if ws.is_file():
            text = ws.read_text(errors="replace")
            src_res, dst_res = str(src.resolve()), str(dst.resolve())
            text = text.replace(src_res, dst_res).replace(str(src), str(dst))
            (dst_build / "workspace-state.json").write_text(text)
    src_res_file, dst_res_file = src / "Package.resolved", dst / "Package.resolved"
    if (
        src_res_file.is_file()
        and dst_res_file.is_file()
        and src_res_file.read_bytes() != dst_res_file.read_bytes()
    ):
        shutil.copy2(src_res_file, dst_res_file)


XCODE_TEST_ACTIONS = frozenset({"test", "test-without-building"})


def xcode_bundle_arg(
    cmd: list[str], segments: Callable[[list[str]], list[list[str]]]
) -> str | None:
    """Return the `-resultBundlePath` value from an `xcodebuild` gate command, if any."""
    for seg in segments(cmd):
        if not (
            any(Path(tok).name == "xcodebuild" for tok in seg)
            and XCODE_TEST_ACTIONS.intersection(seg)
        ):
            continue
        for i, tok in enumerate(seg):
            if tok == "-resultBundlePath" and i + 1 < len(seg):
                return seg[i + 1]
    return None


def _swift_configuration(seg: list[str]) -> str | None:
    for i, tok in enumerate(seg):
        if tok in {"--configuration", "-c"} and i + 1 < len(seg):
            return seg[i + 1]
        if tok.startswith(("--configuration=", "-c=")):
            return tok.partition("=")[2]
    return None


SWIFT_TOP_VALUE = frozenset(
    {"--package-path", "--scratch-path", "--build-path", "-c", "--configuration"}
)


def _is_swift_test_toks(toks: list[str]) -> bool:
    if not toks or Path(toks[0]).name != "swift":
        return False
    i = 1
    while i < len(toks) and toks[i].startswith("-"):
        i += 2 if toks[i] in SWIFT_TOP_VALUE else 1
    return i < len(toks) and toks[i] == "test"


def expand_tool_shell_arg(
    cmd: list[str],
    segments: Callable[[list[str]], list[list[str]]],
    tool: str,
    raw_arg: str,
    root_pkg: Path,
    repo_root: Path | None,
) -> str:
    """Expand a shell argument in the env context of the `swift test` or `xcodebuild` segment."""
    shell_env: dict[str, str] = {}
    for seg in segments(cmd):
        pref, unsets, toks = split_env_prefix_full(seg)
        if not toks:
            assign_expanded(shell_env, pref, root_pkg, os.environ, repo_root)
            continue
        if toks[0] == "export":
            apply_shell_export(shell_env, toks, root_pkg, os.environ, repo_root)
            continue
        matched = (
            _is_swift_test_toks(toks)
            if tool == "swift-test"
            else (
                any(Path(t).name == tool for t in toks)
                and (
                    tool != "xcodebuild" or bool(XCODE_TEST_ACTIONS.intersection(toks))
                )
            )
        )
        if matched:
            seg_env = {k: v for k, v in shell_env.items() if k not in unsets}
            assign_expanded(seg_env, pref, root_pkg, os.environ, repo_root)
            return expand_shell_value(
                raw_arg, root_pkg, {**os.environ, **seg_env}, repo_root
            )
    return raw_arg


def _resolve_swift_pkg_arg(
    gate: Gate,
    segments: Callable[[list[str]], list[list[str]]],
    raw_arg: str | None,
    root_pkg: Path | None,
    repo_root: Path | None,
) -> str | None:
    if not raw_arg:
        return None
    expanded = (
        expand_tool_shell_arg(
            gate["command"], segments, "swift-test", raw_arg, root_pkg, repo_root
        )
        if root_pkg is not None and is_shell_wrapper(gate["command"])
        else raw_arg
    )
    if root_pkg is None:
        return expanded
    pkg_res = root_pkg.resolve()
    cand = (
        Path(expanded) if Path(expanded).is_absolute() else pkg_res / expanded
    ).resolve()
    if cand == pkg_res:
        return None
    if cand.is_relative_to(pkg_res):
        return cand.relative_to(pkg_res).as_posix()
    if repo_root is not None and cand.is_relative_to(repo_root.resolve()):
        return os.path.relpath(cand, pkg_res).replace("\\", "/")
    return expanded


def _find_swift_seg(
    cmd: list[str], segments: Callable[[list[str]], list[list[str]]]
) -> list[str] | None:
    for seg in segments(cmd):
        _, _, toks = split_env_prefix_full(seg)
        if _is_swift_test_toks(toks):
            return toks
    return None


def swift_package_rel(
    gate: Gate,
    segments: Callable[[list[str]], list[list[str]]],
    *,
    root_pkg: Path | None = None,
    repo_root: Path | None = None,
) -> str | None:
    """Return detached-tree-relative `--package-path` for a SwiftPM gate command, if any."""
    swift_seg = _find_swift_seg(gate["command"], segments)
    raw = _swift_package_path(swift_seg) if swift_seg is not None else None
    return _resolve_swift_pkg_arg(gate, segments, raw, root_pkg, repo_root)


def swift_command(
    root_pkg: Path,
    work_pkg: Path,
    gate: Gate,
    rel_test: str,
    test_name: str,
    *,
    is_shell: Callable[[list[str]], bool],
    segments: Callable[[list[str]], list[list[str]]],
    repo_root: Path | None = None,
) -> list[str] | None:
    """Build a single-test `xcodebuild` or `swift test` command for `rel_test::test_name`."""
    cmd = gate["command"]
    joined = " ".join(cmd)
    src = (
        work_pkg / rel_test if (work_pkg / rel_test).is_file() else root_pkg / rel_test
    )
    cls = _swift_declaring_class(src, test_name)
    if "xcodebuild" in joined:
        target = _xcode_target_for(root_pkg, work_pkg, rel_test)
        cls_name = cls or PurePosixPath(rel_test).stem
        return _xcode_command(
            cmd,
            f"-only-testing:{target}/{cls_name}/{test_name}",
            is_shell,
            segments,
            root_pkg,
            work_pkg,
            repo_root,
        )
    swift_seg = _find_swift_seg(cmd, segments)
    if swift_seg is None:
        return None
    pkg_arg = _resolve_swift_pkg_arg(
        gate, segments, _swift_package_path(swift_seg), root_pkg, repo_root
    )
    pkg_flags = ["--package-path", pkg_arg] if pkg_arg else []
    raw_cfg = _swift_configuration(swift_seg)
    cfg = (
        expand_tool_shell_arg(cmd, segments, "swift-test", raw_cfg, root_pkg, repo_root)
        if raw_cfg and is_shell(cmd)
        else raw_cfg
    )
    cfg_flags = ["--configuration", cfg] if cfg else []
    spm_root = root_pkg / pkg_arg if pkg_arg else root_pkg
    spm_work = work_pkg / pkg_arg if pkg_arg else work_pkg
    spm_rel = rel_test
    if pkg_arg:
        prefix = pkg_arg.strip("/") + "/"
        if spm_rel.startswith(prefix):
            spm_rel = spm_rel.removeprefix(prefix)
    module = _swift_package_target(spm_root, spm_work, spm_rel)
    if module is not None:
        flt = (
            rf"^{re.escape(module)}\.{re.escape(cls)}/{re.escape(test_name)}(\(\))?$"
            if cls is not None
            else rf"^{re.escape(module)}[./]{re.escape(test_name)}(\(\))?$"
        )
    else:
        flt = (
            rf"(^|\.){re.escape(cls)}/{re.escape(test_name)}(\(\))?$"
            if cls is not None
            else rf"(^|\.|/){re.escape(test_name)}(\(\))?$"
        )
    return [
        *managed_command(["swift"], root_pkg),
        "test",
        *pkg_flags,
        *cfg_flags,
        "--skip-update",
        "--disable-automatic-resolution",
        "--filter",
        flt,
    ]
