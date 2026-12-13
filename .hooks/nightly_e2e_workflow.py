"""Nightly staging E2E GitHub Actions workflow template rendering and validation."""

from __future__ import annotations

import json
import re
import shlex
import subprocess
import sys
import urllib.parse as urlparse
from argparse import Namespace
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import TYPE_CHECKING, cast

if TYPE_CHECKING:
    from nightly_e2e import ConfirmResult, CorsProbeSpec, Finding, NightlyConfig

CHECKOUT_ACTION = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1"
CORS_REPORT_PATH = ".hard-eng/nightly-cors-findings.json"
SUITE_REPORT_PATH = ".hard-eng/nightly-suite-findings.json"
CRON_BOUNDS = ((0, 59), (0, 23), (1, 31), (1, 12), (0, 7))
CRON_NAMES: tuple[dict[str, int], ...] = (
    {},
    {},
    {},
    {
        name: i + 1
        for i, name in enumerate(
            (
                "JAN",
                "FEB",
                "MAR",
                "APR",
                "MAY",
                "JUN",
                "JUL",
                "AUG",
                "SEP",
                "OCT",
                "NOV",
                "DEC",
            )
        )
    },
    {
        name: i
        for i, name in enumerate(("SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"))
    },
)

PINNED_CHECKOUT_RE = re.compile(r"^actions/checkout@[0-9a-f]{40}\b")
UNPINNED_CHECKOUT_RE = re.compile(r"actions/checkout@(?!([0-9a-f]{40})\b)")
CORS_STEP_RE = re.compile(
    r"(?m)^\s*python3\s+\.hooks/hard-eng\.py\s+nightly-e2e\s+cors-check(?:\s|$)"
)
CLEANUP_STEP_RE = re.compile(
    r"(?m)^\s*python3\s+\.hooks/hard-eng\.py\s+e2e-cleanup(?:\s|$)"
)
FILE_ISSUES_STEP_RE = re.compile(
    r"(?m)^\s*python3\s+\.hooks/hard-eng\.py\s+nightly-e2e\s+file-issues(?:\s|$)"
)
FAILURE_PATH_IF_RE = re.compile(
    r"^always\(\)(?:\s*&&\s*(?:!cancelled\(\)|steps\.validate\.outcome\s*==\s*'success'))?$"
)
INLINE_COMMENT_RE = re.compile(r"\s+#.*$")
CLOSES_ISSUE_RE = re.compile(
    r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#([1-9][0-9]*)\b"
)
PLAN_CLOSES_RE = re.compile(
    r"(?im)^(?:\s*[-*]\s+)?(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\s+#([1-9][0-9]*)\b"
)
NEGATED_CLOSE_RE = re.compile(
    r"(?i)\b(?:not|never|no|without|don['’]t|doesn['’]t|didn['’]t|won['’]t|cannot|can['’]t)\b[^.;:!?\n,(]*$"
)
REVERT_COMMIT_RE = re.compile(r"(?im)^This reverts commit ([0-9a-f]{7,40})\b\.?$")
SCRUB_PIPE = (
    'python3 -c \'import pathlib, sys; sys.path.insert(0, ".hooks"); '
    "from nightly_e2e import scrub_text; "
    'sys.stdout.write(scrub_text(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8", errors="replace")))\' "$log"'
)

WORKFLOW_TEMPLATE = (
    "name: Nightly Staging E2E\n\non:\n  schedule:\n    - cron: {schedule}\n\n"
    "permissions: {{}}\n\nconcurrency:\n"
    "  group: nightly-e2e-${{{{ github.ref }}}}\n  cancel-in-progress: false\n\n"
    "jobs:\n  nightly-e2e:\n    name: nightly-e2e\n    runs-on: ubuntu-latest\n"
    "    timeout-minutes: 30\n    permissions:\n      contents: read\n"
    "      issues: write  # file deduplicated nightly-e2e issues\n"
    '{env_block}    env:\n      HARD_ENG_E2E_RUN_ID: "nightly-${{{{ github.run_id }}}}"\n'
    "      E2E_BASE_URL: {url}\n    steps:\n      - uses: {checkout}\n"
    "        with:\n          persist-credentials: false\n"
    "      - name: Validate nightly_e2e workflow matches config\n"
    "        id: validate\n        timeout-minutes: 2\n"
    "        run: python3 .hooks/hard-eng.py nightly-e2e validate-workflow\n"
    "{cors_step}{cmd_step}"
    "      - name: File deduplicated nightly E2E issues\n"
    "        if: always() && steps.validate.outcome == 'success'\n"
    "        timeout-minutes: 3\n"
    "        env:\n          GH_TOKEN: ${{{{ github.token }}}}\n        run: |\n"
    "          files=()\n"
    f"          for f in {CORS_REPORT_PATH} {SUITE_REPORT_PATH}; do\n"
    '            if [ -f "$f" ]; then files+=("$f"); fi\n'
    "          done\n"
    '          if [ "${{#files[@]}}" -gt 0 ]; then\n'
    '            python3 .hooks/hard-eng.py nightly-e2e file-issues --findings "${{files[@]}}"\n'
    "          fi\n      - name: Verify no tagged E2E leftovers remain\n"
    "        if: always() && steps.validate.outcome == 'success'\n"
    "        timeout-minutes: 2\n        run: |\n"
    "          log=$(mktemp)\n"
    "          trap 'rm -f \"$log\"' EXIT\n"
    "          set +e\n"
    '          python3 .hooks/hard-eng.py e2e-cleanup >"$log" 2>&1\n'
    "          rc=$?\n"
    f"          {SCRUB_PIPE}\n"
    '          exit "$rc"\n{fail_step}'
)


def _scrubbed_run(cmd: str, note: str = "") -> str:
    head = f"          # {note}\n" if note else ""
    return (
        f"{head}          log=$(mktemp)\n"
        "          trap 'rm -f \"$log\"' EXIT\n"
        "          set +e\n"
        f'          {cmd} >"$log" 2>&1\n'
        "          rc=$?\n"
        f"          {SCRUB_PIPE}\n"
        '          exit "$rc"\n'
    )


def render_nightly_workflow(config: NightlyConfig) -> str:
    """Render an actionlint/zizmor-clean opt-in nightly staging E2E GitHub Actions workflow."""
    has_cors, cmd = bool(config["cors_error_endpoints"]), shlex.join(config["command"])
    if not has_cors and not cmd:
        raise ValueError(
            "nightly_e2e requires at least one of command or cors_error_endpoints to render a workflow"
        )
    env = (
        f"    environment: {json.dumps(config['environment'])}\n"
        if config["environment"]
        else ""
    )
    cors = (
        "      - name: Check CORS headers on 4xx/429/5xx error responses\n"
        "        id: cors\n        timeout-minutes: 5\n"
        f"        run: python3 .hooks/hard-eng.py nightly-e2e cors-check --out {CORS_REPORT_PATH}\n"
        "        continue-on-error: true\n"
        if has_cors
        else ""
    )
    note = "HE-SEND-LIMIT: command must provision prerequisites and use sandbox/capture or isolated staging provider accounts."
    run = (
        "      - name: Run deterministic nightly E2E suite\n"
        "        id: suite\n        timeout-minutes: 16\n        env:\n"
        f"          HARD_ENG_NIGHTLY_FINDINGS: {SUITE_REPORT_PATH}\n        run: |\n"
        f"{_scrubbed_run(cmd, note)}"
        "        continue-on-error: true\n"
        if cmd
        else ""
    )
    outcomes = [
        *(["steps.cors.outcome == 'failure'"] if has_cors else []),
        *(["steps.suite.outcome == 'failure'"] if cmd else []),
    ]
    fail_step = (
        "      - name: Fail job when nightly checks failed\n"
        f"        if: {' || '.join(outcomes)}\n"
        "        run: exit 1\n"
    )
    return WORKFLOW_TEMPLATE.format(
        schedule=json.dumps(config["schedule"]),
        url=json.dumps(config["url"]),
        checkout=CHECKOUT_ACTION,
        env_block=env,
        cors_step=cors,
        cmd_step=run,
        fail_step=fail_step,
    )


def _active_shell(run: str) -> str:
    lines: list[str] = []
    for raw in run.splitlines():
        s = raw.lstrip()
        if not s or s.startswith("#"):
            continue
        lines.append(INLINE_COMMENT_RE.sub("", raw))
    return "\n".join(lines)


def _step_has(
    step: object, pattern: re.Pattern[str], *, need_scrub: bool = False
) -> bool:
    if not isinstance(step, dict) or not isinstance(run := step.get("run"), str):
        return False
    active = _active_shell(run)
    return bool(pattern.search(active)) and (not need_scrub or "scrub_text" in active)


def _failure_step_matches(
    step: object, pattern: re.Pattern[str], *, need_scrub: bool = False
) -> bool:
    if not isinstance(step, dict):
        return False
    cond = str(step.get("if") or "").strip()
    return bool(FAILURE_PATH_IF_RE.fullmatch(cond)) and _step_has(
        step, pattern, need_scrub=need_scrub
    )


def _is_pos_int(v: object) -> bool:
    return isinstance(v, int) and not isinstance(v, bool) and v > 0


def _check_schedule(wf: str, parsed: dict[object, object], want_cron: str) -> list[str]:
    triggers = parsed.get("on", parsed.get(True))
    sched = triggers.get("schedule") if isinstance(triggers, dict) else None
    if not isinstance(sched, list) or not any(
        isinstance(e, dict) and str(e.get("cron") or "").strip() == want_cron
        for e in sched
    ):
        return [f"{wf}: `on.schedule` must match configured schedule `{want_cron}`"]
    return []


def _suite_step_matches(step: object, want_cmd: str) -> bool:
    if (
        not want_cmd
        or not isinstance(step, dict)
        or not isinstance(run := step.get("run"), str)
    ):
        return False
    active = _active_shell(run)
    if "scrub_text" not in active:
        return False
    return any(
        line.strip().removesuffix('>"$log" 2>&1').strip() == want_cmd
        for line in active.splitlines()
    )


def _timeout_budget_issues(wf: str, job_to: object, steps: list[object]) -> list[str]:
    if not _is_pos_int(job_to):
        return [f"{wf}: nightly-e2e job must set positive integer timeout-minutes"]
    total = 0
    for s in steps:
        if not isinstance(s, dict) or not isinstance(s.get("run"), str):
            continue
        if str(s.get("run")).strip() == "exit 1":
            continue
        st = s.get("timeout-minutes")
        if not _is_pos_int(st):
            return [f"{wf}: workflow step missing integer timeout-minutes"]
        total += cast(int, st)
    if total + 2 > cast(int, job_to):
        return [
            f"{wf}: sum of step timeouts ({total}m + 2m margin) exceeds job timeout ({job_to}m)"
        ]
    return []


def _producer_issues(
    wf: str, job: dict[object, object], steps: list[object], config: NightlyConfig
) -> list[str]:
    issues: list[str] = []
    want_cors, want_cmd = (
        bool(config["cors_error_endpoints"]),
        shlex.join(config["command"]),
    )
    cors_steps = [s for s in steps if _step_has(s, CORS_STEP_RE)]
    if want_cors != bool(cors_steps):
        issues.append(
            f"{wf}: CORS step mismatch with configured cors_error_endpoints; rerun nightly-e2e render-workflow --write"
        )
    suite_steps = [s for s in steps if _suite_step_matches(s, want_cmd)]
    if bool(want_cmd) != bool(suite_steps):
        issues.append(
            f"{wf}: suite step must run configured command with scrubbed output; rerun nightly-e2e render-workflow --write"
        )
    issues.extend(_timeout_budget_issues(wf, job.get("timeout-minutes"), steps))
    return issues


def _job_contract_issues(
    wf: str, job: dict[object, object], config: NightlyConfig
) -> list[str]:
    issues: list[str] = []
    if job.get("permissions") != {"contents": "read", "issues": "write"}:
        issues.append(
            f"{wf}: nightly-e2e job must declare exact permissions contents: read and issues: write"
        )
    env = job.get("env")
    if (
        not isinstance(env, dict)
        or str(env.get("E2E_BASE_URL") or "").rstrip("/") != config["url"]
    ):
        issues.append(
            f"{wf}: nightly-e2e env.E2E_BASE_URL must match configured url ({config['url']})"
        )
    if str(job.get("environment") or "") != config["environment"]:
        issues.append(
            f"{wf}: nightly-e2e environment must match configured environment ({config['environment']!r})"
        )
    raw_steps = job.get("steps")
    steps: list[object] = raw_steps if isinstance(raw_steps, list) else []
    if not any(
        isinstance(s, dict) and PINNED_CHECKOUT_RE.match(str(s.get("uses") or ""))
        for s in steps
    ):
        issues.append(f"{wf}: nightly-e2e job missing SHA-pinned actions/checkout step")
    if not any(_failure_step_matches(s, FILE_ISSUES_STEP_RE) for s in steps):
        issues.append(
            f"{wf}: nightly-e2e job missing active failure-path `hard-eng.py nightly-e2e file-issues` step"
        )
    if not any(
        _failure_step_matches(s, CLEANUP_STEP_RE, need_scrub=True) for s in steps
    ):
        issues.append(
            f"{wf}: nightly-e2e job missing active failure-path scrubbed `hard-eng.py e2e-cleanup` step"
        )
    issues.extend(_producer_issues(wf, job, steps, config))
    return issues


def _extra_job_permissions_ok(perms: object) -> bool:
    return (
        isinstance(perms, dict)
        and set(perms) <= {"contents"}
        and perms.get("contents") in (None, "read")
    )


def _jobs_contract_issues(wf: str, jobs: object, config: NightlyConfig) -> list[str]:
    if not isinstance(jobs, dict) or not jobs:
        return [f"{wf}: workflow has no jobs"]
    target = jobs.get("nightly-e2e")
    if not isinstance(target, dict):
        return [f"{wf}: workflow must define a `nightly-e2e` job"]
    issues = _job_contract_issues(wf, target, config)
    for name, job in jobs.items():
        if name != "nightly-e2e" and (
            not isinstance(job, dict)
            or not _extra_job_permissions_ok(job.get("permissions"))
        ):
            issues.append(
                f"{wf}: extra job `{name}` must restrict permissions to empty or contents: read"
            )
    return issues


def validate_nightly_workflow(
    root: Path, config: NightlyConfig, text: str | None = None
) -> list[str]:
    """Validate the nightly E2E workflow schedule, config parity, permissions, timeouts, filing, and cleanup."""
    import yaml

    wf = config["workflow"]
    if not config["command"] and not config["cors_error_endpoints"]:
        return [
            f"{wf}: nightly_e2e requires at least one of command or cors_error_endpoints"
        ]
    if text is None:
        if not (wf_path := root / wf).is_file():
            return [f"{wf}: missing; run nightly-e2e render-workflow --write"]
        text = wf_path.read_text(encoding="utf-8")
    try:
        parsed = yaml.safe_load(text)
    except yaml.YAMLError as err:
        return [f"{wf}: invalid YAML: {err}"]
    if not isinstance(parsed, dict):
        return [f"{wf}: workflow must be a YAML mapping"]
    issues = _check_schedule(wf, parsed, config["schedule"])
    if UNPINNED_CHECKOUT_RE.search(text):
        issues.append(f"{wf}: pin actions/checkout to a 40-char SHA")
    if parsed.get("permissions") != {}:
        issues.append(f"{wf}: declare top-level `permissions: {{}}`")
    issues.extend(_jobs_contract_issues(wf, parsed.get("jobs"), config))
    return issues


def _cron_atom(token: str, lo: int, hi: int, names: dict[str, int]) -> int | None:
    if token.isdigit():
        val = int(token)
        return val if lo <= val <= hi else None
    return names.get(token.upper())


def _valid_cron_part(part: str, lo: int, hi: int, names: dict[str, int]) -> bool:
    if not part or part.count("/") > 1:
        return False
    base, sep, step = part.partition("/")
    if sep and (not step.isdigit() or int(step) < 1):
        return False
    if base == "*":
        return True
    if "-" in base:
        a, _, b = base.partition("-")
        va, vb = _cron_atom(a, lo, hi, names), _cron_atom(b, lo, hi, names)
        return va is not None and vb is not None and va <= vb
    return _cron_atom(base, lo, hi, names) is not None


def valid_cron(fields: list[str]) -> bool:
    """Validate 5-field GitHub Actions schedule cron ranges including named months and weekdays."""
    return len(fields) == 5 and all(
        bool(f) and all(_valid_cron_part(p, lo, hi, names) for p in f.split(","))
        for f, (lo, hi), names in zip(fields, CRON_BOUNDS, CRON_NAMES, strict=True)
    )


def valid_workflow_path(wf: str) -> bool:
    """Require a direct YAML child under `.github/workflows/` with no traversal."""
    parts = Path(wf).parts
    return (
        len(parts) == 3
        and parts[:2] == (".github", "workflows")
        and parts[2] not in (".yml", ".yaml")
        and wf.endswith((".yml", ".yaml"))
        and ".." not in parts
        and "\\" not in wf
    )


def workflow_command(root: Path, cfg: NightlyConfig, action: str, write: bool) -> int:
    """Handle `nightly-e2e render-workflow` and `nightly-e2e validate-workflow`."""
    if action == "render-workflow":
        rendered = render_nightly_workflow(cfg)
        if not write:
            sys.stdout.write(rendered)
            return 0
        from project_files import replace_file

        target = root / cfg["workflow"]
        target.parent.mkdir(parents=True, exist_ok=True)
        replace_file(target, rendered)
        print(cfg["workflow"])
        return 0
    from tool_setup import ensure_python_runtime

    ensure_python_runtime()
    if problems := validate_nightly_workflow(root, cfg):
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"{cfg['workflow']}: valid.")
    return 0


def strip_code_fences(text: str) -> str:
    """Remove Markdown fenced code blocks and blockquote lines before scanning declarations."""
    out: list[str] = []
    fence = ""
    for line in text.splitlines():
        s = line.lstrip()
        if fence:
            if s.startswith(fence):
                fence = ""
            continue
        if s.startswith(("```", "~~~")):
            fence = s[:3]
            continue
        if not s.startswith(">"):
            out.append(line)
    return "\n".join(out)


def _operative_closes(text: str, *, line_start: bool = False) -> set[int]:
    pat = PLAN_CLOSES_RE if line_start else CLOSES_ISSUE_RE
    found: set[int] = set()
    for line in strip_code_fences(text).splitlines():
        for m in pat.finditer(line):
            if not NEGATED_CLOSE_RE.search(line[: m.start()]):
                found.add(int(m.group(1)))
    return found


def _reverted_issues(
    root: Path, msg: str, commit_issues: Mapping[str, set[int]]
) -> set[int]:
    nums = _operative_closes(msg)
    for target in REVERT_COMMIT_RE.findall(msg):
        matched = [v for k, v in commit_issues.items() if k.startswith(target)]
        if matched:
            for s in matched:
                nums.update(s)
            continue
        done = subprocess.run(
            ["git", "show", "-s", "--format=%B", target],
            cwd=root,
            capture_output=True,
            text=True,
            errors="replace",
            check=False,
        )
        if done.returncode == 0:
            nums.update(_operative_closes(done.stdout))
    return nums


def branch_closing_issues(root: Path, base: str, texts: Sequence[str]) -> set[int]:
    """Collect operative non-reverted closing issue numbers from branch commits and plans."""
    closed: set[int] = set()
    commit_issues: dict[str, set[int]] = {}
    if base and base != "HEAD":
        cmd = ["git", "log", "--reverse", "--format=%x1e%H%n%B", f"{base}..HEAD"]
        done = subprocess.run(
            cmd, cwd=root, capture_output=True, text=True, errors="replace", check=False
        )
        if done.returncode == 0:
            for chunk in done.stdout.split("\x1e"):
                if "\n" not in chunk:
                    continue
                sha, msg = chunk.split("\n", 1)
                if not (sha := sha.strip()) or not (msg := msg.strip()):
                    continue
                first = msg.splitlines()[0].lstrip().lower()
                if first.startswith("revert ") or REVERT_COMMIT_RE.search(msg):
                    closed.difference_update(_reverted_issues(root, msg, commit_issues))
                else:
                    nums = _operative_closes(msg)
                    commit_issues[sha] = nums
                    closed.update(nums)
    for text in texts:
        closed.update(_operative_closes(text, line_start=True))
    return closed


def _load_json_list(path: Path, key: str, flag: str) -> list[object]:
    raw = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, dict) or not isinstance(raw.get(key), list):
        raise TypeError(f"{flag} JSON must be an object {{{key!r}: [...]}}")
    return cast(list[object], raw[key])


def _finding_from_json(raw: object) -> tuple[Finding, bool]:
    from nightly_e2e import Finding, _is_int

    if not isinstance(raw, dict):
        raise TypeError("Each finding entry must be a JSON object")
    route, kind = raw.get("route"), raw.get("kind")
    if not isinstance(route, str) or not route.strip():
        raise ValueError("Each finding entry requires a nonempty 'route' string")
    if not isinstance(kind, str) or not kind.strip():
        raise ValueError("Each finding entry requires a nonempty 'kind' string")
    st, hdrs, errs = (
        raw.get("status"),
        raw.get("cors_headers"),
        raw.get("console_errors"),
    )
    f = Finding(
        route,
        kind,
        str(raw.get("url") or route),
        str(raw.get("detail") or f"{kind} on {route}"),
        cast(int, st) if _is_int(st) else None,
        {str(k): str(v) for k, v in hdrs.items()} if isinstance(hdrs, dict) else None,
        tuple(str(e) for e in errs) if isinstance(errs, list) else (),
        str(raw.get("network_summary") or ""),
        "infra" if raw.get("category") == "infra" else "product",
    )
    return f, raw.get("confirmed") is not True


def _finding_to_dict(f: Finding, *, confirmed: bool) -> dict[str, object]:
    from nightly_e2e import (
        failure_fingerprint,
        normalize_kind,
        normalize_route,
        scrub_text,
        scrub_url,
    )

    return {
        "fingerprint": failure_fingerprint(f.route, f.kind),
        "route": normalize_route(f.route),
        "kind": normalize_kind(f.kind),
        "url": scrub_url(f.url),
        "status": f.status,
        "cors_headers": (
            {k: scrub_text(v) for k, v in f.cors_headers.items()}
            if f.cors_headers is not None
            else None
        ),
        "console_errors": [scrub_text(e) for e in f.console_errors],
        "network_summary": scrub_text(f.network_summary),
        "detail": scrub_text(f.detail),
        "category": f.category,
        "confirmed": confirmed,
    }


def _require_config(root: Path) -> NightlyConfig:
    from nightly_e2e import load_nightly_config

    if (cfg := load_nightly_config(root)) is None:
        raise ValueError("nightly_e2e is not enabled in hard-eng.gates.json")
    return cfg


def _run_live_cors_probes(base: str, specs: Sequence[CorsProbeSpec]) -> ConfirmResult:
    import nightly_e2e

    pairs = [
        (s, h) for s in specs if (h := nightly_e2e.probe_cors_error_endpoint(base, s))
    ]
    by_id = {id(h): s for s, h in pairs}
    return nightly_e2e.confirm_findings(
        [h for _, h in pairs],
        lambda it: nightly_e2e.probe_cors_error_endpoint(base, by_id[id(it)]),
    )


def _cors_check_source(
    root: Path, args: Namespace
) -> tuple[ConfirmResult, list[tuple[Finding, bool]] | None]:
    import nightly_e2e

    if args.responses is not None:
        raw = _load_json_list(Path(args.responses), "responses", "--responses")
        rec = nightly_e2e._evaluate_recorded(raw, args.origin)
        return nightly_e2e.ConfirmResult([f for f, _ in rec], [], []), rec
    if args.url:
        u = urlparse.urlsplit(args.url)
        if u.scheme != "https" or not u.netloc or u.username or u.password:
            raise ValueError("--url must be a credential-free https:// URL")
        if not args.origin:
            raise ValueError("--url requires an explicit cross-origin --origin")
        origin = nightly_e2e._origin_of(
            nightly_e2e._hosted_url(args.origin, "--origin")
        )
        base = f"{u.scheme}://{u.netloc}"
        if origin == nightly_e2e._origin_of(base):
            raise ValueError(
                "--origin must differ from --url host (cross-origin required)"
            )
        path = (u.path or "/") + (f"?{u.query}" if u.query else "")
        return _run_live_cors_probes(base, [{"path": path, "origin": origin}]), None
    cfg = _require_config(root)
    return _run_live_cors_probes(cfg["url"], cfg["cors_error_endpoints"]), None


def _cmd_cors_check(root: Path, args: Namespace) -> int:
    from nightly_e2e import normalize_kind, normalize_route, scrub_text

    res, recorded = _cors_check_source(root, args)
    if args.out is not None:
        out = Path(args.out)
        out.parent.mkdir(parents=True, exist_ok=True)
        entries = (
            [_finding_to_dict(f, confirmed=c) for f, c in recorded]
            if recorded is not None
            else [_finding_to_dict(f, confirmed=True) for f in res.confirmed]
        )
        report = {
            "findings": entries,
            "infra_failures": [
                _finding_to_dict(f, confirmed=True) for f in res.infra_failures
            ],
            "transient_blips": [
                _finding_to_dict(f, confirmed=False) for f in res.transient_blips
            ],
        }
        out.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    failures = [*res.confirmed, *res.infra_failures]
    for it in failures:
        print(
            f"FAIL {normalize_route(it.route)} {normalize_kind(it.kind)}: {scrub_text(it.detail)}",
            file=sys.stderr,
        )
    if not failures:
        print("Nightly E2E CORS error check passed (0 confirmed findings).")
    return 1 if failures else 0


def _cmd_file_issues(root: Path, args: Namespace) -> int:
    from nightly_e2e import _is_infra, file_nightly_issues

    paths = [Path(p) for p in (args.findings or ())]
    if not paths:
        raise ValueError("nightly-e2e file-issues requires --findings <path>")
    cfg = _require_config(root)
    entries = [e for p in paths for e in _load_json_list(p, "findings", "--findings")]
    confirmed = [
        f
        for f, skip in (_finding_from_json(x) for x in entries)
        if not skip and not _is_infra(f)
    ]
    res = file_nightly_issues(root, cfg, confirmed)
    print(
        f"Nightly E2E issues: {len(res.filed)} filed, {len(res.skipped_duplicates)} duplicate(s) skipped, "
        f"{len(res.deferred_by_cap)} deferred by HE-SEND-LIMIT cap (max {cfg['max_issues_per_run']})."
    )
    for fp, url in res.filed:
        print(f"  {fp} -> {url}")
    return 0


def _disabled_workflow_path(root: Path) -> str:
    from nightly_e2e import DEFAULT_WORKFLOW

    if (p := root / "hard-eng.gates.json").is_file():
        data = json.loads(p.read_text(encoding="utf-8"))
        blk = data.get("nightly_e2e") if isinstance(data, dict) else None
        if (
            isinstance(blk, dict)
            and isinstance(w := blk.get("workflow"), str)
            and w.strip()
        ):
            return w.strip()
    return DEFAULT_WORKFLOW


def run_nightly_command(root: Path, args: Namespace) -> int:
    """Dispatch `python3 .hooks/hard-eng.py nightly-e2e <action>`."""
    from nightly_e2e import load_nightly_config

    action = str(args.action)
    if action == "render-workflow":
        return workflow_command(root, _require_config(root), action, bool(args.write))
    if action == "validate-workflow":
        if (cfg := load_nightly_config(root)) is None:
            wf = _disabled_workflow_path(root)
            if (root / wf).is_file():
                print(
                    f"{wf}: nightly_e2e is disabled; delete {wf} to stop scheduled GitHub Actions runs",
                    file=sys.stderr,
                )
                return 1
            raise ValueError("nightly_e2e is not enabled in hard-eng.gates.json")
        return workflow_command(root, cfg, action, False)
    return (
        _cmd_cors_check(root, args)
        if action == "cors-check"
        else _cmd_file_issues(root, args)
    )
