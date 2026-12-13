"""Nightly staging E2E GitHub Actions workflow template rendering and validation."""

from __future__ import annotations

import json
import re
import shlex
import sys
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from nightly_e2e import NightlyConfig

CHECKOUT_ACTION = "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1"
CORS_REPORT_PATH = ".hard-eng/nightly-cors-findings.json"
SUITE_REPORT_PATH = ".hard-eng/nightly-suite-findings.json"
CRON_BOUNDS = ((0, 59), (0, 23), (1, 31), (1, 12), (0, 7))

PINNED_CHECKOUT_RE = re.compile(r"^actions/checkout@[0-9a-f]{40}\b")
UNPINNED_CHECKOUT_RE = re.compile(r"actions/checkout@(?!([0-9a-f]{40})\b)")
CLEANUP_STEP_RE = re.compile(r"\bhard-eng\.py\s+e2e-cleanup\b")
FILE_ISSUES_STEP_RE = re.compile(r"\bhard-eng\.py\s+nightly-e2e\s+file-issues\b")
DISABLED_ALWAYS_RE = re.compile(r"(?i)\bfalse\s*&&|&&\s*false\b|!\s*always\(\)")

WORKFLOW_TEMPLATE = (
    "name: Nightly Staging E2E\n\non:\n  schedule:\n    - cron: {schedule}\n\n"
    "permissions: {{}}\n\nconcurrency:\n"
    "  group: nightly-e2e-${{{{ github.ref }}}}\n  cancel-in-progress: false\n\n"
    "jobs:\n  nightly-e2e:\n    name: nightly-e2e\n    runs-on: ubuntu-latest\n"
    "    timeout-minutes: 30\n    permissions:\n      contents: read\n      issues: write  # file deduplicated nightly-e2e issues\n"
    '{env_block}    env:\n      HARD_ENG_E2E_RUN_ID: "nightly-${{{{ github.run_id }}}}"\n'
    "      E2E_BASE_URL: {url}\n    steps:\n      - uses: {checkout}\n"
    "        with:\n          persist-credentials: false\n"
    "      - name: Check nightly_e2e config\n        id: config\n        run: |\n"
    "          python3 -c '\n"
    "          import json, os, pathlib\n"
    '          p = pathlib.Path("hard-eng.gates.json")\n'
    '          d = json.loads(p.read_text(encoding="utf-8")) if p.is_file() else {{}}\n'
    '          c = d.get("nightly_e2e") if isinstance(d, dict) else None\n'
    '          on = isinstance(c, dict) and c.get("enabled", True) is True\n'
    '          with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:\n'
    '              out.write(f"enabled={{str(on).lower()}}\\n")\n'
    "          '\n{cors_step}{cmd_step}"
    "      - name: File deduplicated nightly E2E issues\n"
    "        if: always() && steps.config.outputs.enabled == 'true'\n"
    "        env:\n          GH_TOKEN: ${{{{ github.token }}}}\n        run: |\n"
    "          files=()\n"
    f"          for f in {CORS_REPORT_PATH} {SUITE_REPORT_PATH}; do\n"
    '            if [ -f "$f" ]; then files+=("$f"); fi\n'
    "          done\n"
    '          if [ "${{#files[@]}}" -gt 0 ]; then\n'
    '            python3 .hooks/hard-eng.py nightly-e2e file-issues --findings "${{files[@]}}"\n'
    "          fi\n      - name: Verify no tagged E2E leftovers remain\n"
    "        if: always() && steps.config.outputs.enabled == 'true'\n"
    "        run: python3 .hooks/hard-eng.py e2e-cleanup\n{fail_step}"
)


def render_nightly_workflow(config: NightlyConfig) -> str:
    """Render an actionlint/zizmor-clean opt-in nightly staging E2E GitHub Actions workflow."""
    env = (
        f"    environment: {json.dumps(config['environment'])}\n"
        if config["environment"]
        else ""
    )
    has_cors, cmd = bool(config["cors_error_endpoints"]), shlex.join(config["command"])
    cors = (
        "      - name: Check CORS headers on 4xx/429/5xx error responses\n"
        "        id: cors\n"
        "        if: steps.config.outputs.enabled == 'true'\n"
        f"        run: python3 .hooks/hard-eng.py nightly-e2e cors-check --out {CORS_REPORT_PATH}\n"
        "        continue-on-error: true\n"
        if has_cors
        else ""
    )
    run = (
        "      - name: Run deterministic nightly E2E suite\n"
        "        id: suite\n"
        "        if: steps.config.outputs.enabled == 'true'\n"
        "        env:\n"
        f"          HARD_ENG_NIGHTLY_FINDINGS: {SUITE_REPORT_PATH}\n"
        f"        run: {json.dumps(cmd)}\n"
        "        continue-on-error: true\n"
        if cmd
        else ""
    )
    outcomes = [
        *(["steps.cors.outcome == 'failure'"] if has_cors else []),
        *(["steps.suite.outcome == 'failure'"] if cmd else []),
    ]
    cond = f"({' || '.join(outcomes)})" if len(outcomes) > 1 else "".join(outcomes)
    fail_step = (
        "      - name: Fail job when nightly checks failed\n"
        f"        if: steps.config.outputs.enabled == 'true' && {cond}\n"
        "        run: exit 1\n"
        if outcomes
        else ""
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


def _step_matches(step: object, pattern: re.Pattern[str]) -> bool:
    cond = str(step.get("if") or "").strip() if isinstance(step, dict) else ""
    return (
        isinstance(step, dict)
        and isinstance(run := step.get("run"), str)
        and bool(pattern.search(run))
        and "always()" in cond
        and not DISABLED_ALWAYS_RE.search(cond)
    )


def _job_permissions_ok(perms: object) -> bool:
    return (
        isinstance(perms, dict)
        and set(perms) <= {"contents", "issues"}
        and perms.get("contents") in (None, "read")
        and perms.get("issues") in (None, "read", "write")
    )


def _job_contract_issues(wf: str, job: dict[object, object]) -> list[str]:
    issues: list[str] = []
    if not _job_permissions_ok(job.get("permissions")):
        issues.append(
            f"{wf}: nightly job must restrict permissions to contents: read and issues: write"
        )
    steps = job.get("steps") if isinstance(job.get("steps"), list) else []
    if not any(
        isinstance(s, dict) and PINNED_CHECKOUT_RE.match(str(s.get("uses") or ""))
        for s in steps
    ):
        issues.append(f"{wf}: nightly job missing SHA-pinned actions/checkout step")
    if not any(_step_matches(s, FILE_ISSUES_STEP_RE) for s in steps):
        issues.append(
            f"{wf}: nightly job missing `hard-eng.py nightly-e2e file-issues` with active `if: always()`"
        )
    if not any(_step_matches(s, CLEANUP_STEP_RE) for s in steps):
        issues.append(
            f"{wf}: nightly job missing `hard-eng.py e2e-cleanup` with active `if: always()`"
        )
    return issues


def validate_nightly_workflow(
    root: Path, config: NightlyConfig, text: str | None = None
) -> list[str]:
    """Validate the nightly E2E workflow schedule, permissions, pinning, filing, and cleanup."""
    import yaml

    wf = config["workflow"]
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
    issues: list[str] = []
    triggers = parsed.get("on", parsed.get(True))
    if not isinstance(triggers, dict) or "schedule" not in triggers:
        issues.append(f"{wf}: missing `on.schedule` cron trigger")
    if UNPINNED_CHECKOUT_RE.search(text):
        issues.append(f"{wf}: pin actions/checkout to a 40-char SHA")
    if parsed.get("permissions") != {}:
        issues.append(f"{wf}: declare top-level `permissions: {{}}`")
    jobs = parsed.get("jobs")
    if not isinstance(jobs, dict) or not jobs:
        issues.append(f"{wf}: workflow has no jobs")
    else:
        nightly_job = jobs.get("nightly-e2e")
        target = (
            nightly_job
            if isinstance(nightly_job, dict)
            else next((j for j in jobs.values() if isinstance(j, dict)), None)
        )
        if target is None:
            issues.append(f"{wf}: workflow has no valid job mapping")
        else:
            issues.extend(_job_contract_issues(wf, target))
            for name, job in jobs.items():
                if job is not target and (
                    not isinstance(job, dict)
                    or not _job_permissions_ok(job.get("permissions"))
                ):
                    issues.append(
                        f"{wf}: job `{name}` must restrict permissions to contents: read and issues: write"
                    )
    return issues


def _valid_cron_part(part: str, lo: int, hi: int) -> bool:
    if not part or part.count("/") > 1:
        return False
    base, sep, step = part.partition("/")
    if sep and (not step.isdigit() or int(step) < 1):
        return False
    if base == "*":
        return True
    if "-" in base:
        a, _, b = base.partition("-")
        return a.isdigit() and b.isdigit() and lo <= int(a) <= int(b) <= hi
    return base.isdigit() and lo <= int(base) <= hi


def valid_cron(fields: list[str]) -> bool:
    """Validate 5-field GitHub Actions schedule cron ranges."""
    return len(fields) == 5 and all(
        bool(f) and all(_valid_cron_part(p, lo, hi) for p in f.split(","))
        for f, (lo, hi) in zip(fields, CRON_BOUNDS, strict=True)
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
    if problems := validate_nightly_workflow(root, cfg):
        print("\n".join(problems), file=sys.stderr)
        return 1
    print(f"{cfg['workflow']}: valid.")
    return 0
