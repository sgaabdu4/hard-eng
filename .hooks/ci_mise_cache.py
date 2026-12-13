"""Migrate installed GitHub workflows to share base gate caches and cache mise tool installs."""

from __future__ import annotations

import os
import re
import sys
from contextlib import redirect_stdout, suppress
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    import yaml

from ci_jobs import (
    IMPACT_TOKEN,
    JOB_BOUNDARY,
    PERMISSIONS,
    LanguageFilter,
    bootstrap_bun,
    has_swift,
    language_groups,
    with_store_skip,
)
from gate_config import Group
from shards import (
    NATIVE_CACHE_STEP,
    RECORD_STEP,
    SAVE_STEP,
    SEED_STEP,
    SHARE_STEP,
    step_end,
    without_record,
)

MISE_CACHE_STEP = "      - name: Cache mise tool installs\n"
SETUP_BUN = "      - uses: oven-sh/setup-bun@"
CHECKS_STEP = "      - name: Run required checks\n"
DOCS_STEP = "      - name: Run the secret scan for docs-only changes\n"
MISE_CACHE_HIT_ENV = (
    "          MISE_CACHE_HIT: ${{ steps.mise-cache.outputs.cache-hit }}\n"
)
NATIVE_DATA_DIR_ENV = (
    "          HARD_ENG_NATIVE_DATA_DIR: "
    "${{ steps.impact.outputs.mise_store == 'kept' && env.MISE_DATA_DIR || "
    "format('{0}/hard-eng-tools/native/mise/data', runner.temp) }}\n"
)
PLAIN_BUN_IF = "        if: steps.impact.outputs.proven != 'true'\n"
SEED_BUN_IF = re.compile(
    r"(?m)^(      - uses: oven-sh/setup-bun@[^\n]*\n)"
    + re.escape(
        "        if: steps.impact.outputs.proven != 'true' || "
        "(steps.impact.outputs.mise_store != 'kept' && "
        "((steps.impact.outputs.tools != '' && steps.mise-cache.outputs.cache-hit != 'true') || "
        "(steps.impact.outputs.native_tools != '' && steps.native-cache.outputs.cache-hit != 'true')))\n"
    )
)
OLD_BUN_IF = re.compile(
    r"(?m)^(      - uses: oven-sh/setup-bun@[^\n]*\n)        if: steps\.impact\.outputs\.proven != 'true'\n"
)
BARE_INSTALL_LINE = re.compile(
    r'(?m)^(          )(bun x --package="\$MISE_PACKAGE" mise --no-config install [^\n]+) &&$'
)
GUARDED_INSTALL_LINE = re.compile(
    r'(?m)^(          )\{ \[ "\$MISE_CACHE_HIT" = true \] \|\| ([^;\n]+); \} &&$'
)
UNPREFIXED_EXEC_LINE = re.compile(
    r'(?m)^(          )(bun x --package="\$MISE_PACKAGE" mise --no-config exec )'
)
MISE_INSTALL_EXEC_LINE = re.compile(
    r'(?m)^(?P<indent> +)(?:\{ \[ "\$MISE_CACHE_HIT" = true \] \|\| )?'
    r"(?P<launcher>bun x (?:\S+ )+?mise --no-config) "
    r"install (?P<tools>[^&;\n]+)(?:; \})? &&\n"
    r"(?P=indent)MISE_FETCH_REMOTE_VERSIONS_CACHE=1h (?P=launcher) exec (?P=tools) -- "
)
MISE_CHECK_STEP = re.compile(
    r'(?m)^          (?:\{ \[ "\$MISE_CACHE_HIT" = true \] \|\| )?'
    r"(?P<launcher>bun x (?:\S+ )+?mise --no-config) "
    r"install (?P<tools>[\w@.+ -]+)(?:; \})? &&\n"
    r"          MISE_FETCH_REMOTE_VERSIONS_CACHE=1h (?P=launcher) exec (?P=tools) -- "
    r'uv run --no-project --with pyyaml python \.hooks/hard-eng\.py check --base "\$BASE_SHA"\n'
)
DYNAMIC_SDK_TOOLS = "          SDK_TOOLS: ${{ steps.impact.outputs.tools"
MISE_TOKEN = "          GITHUB_TOKEN: ${{ github.token }}\n"
ACTIONS_PERMISSION = (
    "  actions: read # Carry the merged PR's gate cache onto the base branch.\n"
)
CHECKS_PERMISSION = (
    "  checks: read # Verify the upstream release for scaffold-only updates.\n"
)
CALLER_WORKFLOW = "./.github/workflows/hard-eng.yml"
CALLER_PERMISSION_LINES: tuple[tuple[str, str], ...] = (
    ("contents", "contents: read"),
    ("actions", ACTIONS_PERMISSION.strip()),
    ("checks", CHECKS_PERMISSION.strip()),
    ("pull-requests", PERMISSIONS.strip()),
)


def mise_store_kept() -> bool:
    runner_temp = os.environ.get("RUNNER_TEMP")
    mise_data = os.environ.get("MISE_DATA_DIR")
    return bool(
        runner_temp
        and mise_data
        and not Path(mise_data).resolve().is_relative_to(Path(runner_temp).resolve())
    )


def _proven_selected(root: Path, base: str) -> tuple[list[Group], list[Group], bool]:
    from dependency_graph import DOCS_ROLES
    from gate_config import affected_groups, parse_config

    with redirect_stdout(sys.stderr), suppress(OSError, ValueError):
        config = parse_config(
            (root / "hard-eng.gates.json").read_text(), require_impact_review=False
        )
        groups: list[Group] = [
            *config["packages"],
            {"path": ".", "checks": config["shared"]},
        ]
        selected = affected_groups(root, groups, base)
        docs_only = (
            bool(config["packages"])
            and len(selected) == 1
            and all(gate.get("role") in DOCS_ROLES for gate in selected[0]["checks"])
        )
        return selected, groups, docs_only
    return [], [], False


def proven_outputs(
    root: Path,
    base: str,
    shard: str | None,
    languages: LanguageFilter,
    carried: bool,
    mise_kept: bool,
    is_shard: bool,
    skip_carry: bool,
) -> tuple[bool, str]:
    """Compute Swift apple flag and seed-tool outputs for a proven CI push."""
    lines: list[str] = []
    if carried:
        lines.append("base_cache=true")
    apple = False
    if not is_shard and os.environ.get("GITHUB_EVENT_NAME") == "push":
        selected, groups, docs_only = _proven_selected(root, base)
        apple = has_swift(selected)
        if selected and not mise_kept and not skip_carry:
            from ci_setup import impact_tools
            from tool_setup import required_native_packages

            with redirect_stdout(sys.stderr), suppress(OSError, ValueError):
                needed = language_groups(selected, languages)
                if shard is not None:
                    from shards import shard_groups

                    needed = shard_groups(needed, shard)
                seed = impact_tools(root, needed, groups)
                native = required_native_packages(root, needed)
                if seed:
                    lines.append("tools=" + " ".join(seed))
                    if docs_only:
                        lines.append("seed_docs=true")
                    elif bun := bootstrap_bun(seed):
                        lines.append(f"bun={bun}")
                if native:
                    lines.append("native_tools=" + " ".join(native))
    tail = ("\n" + "\n".join(lines)) if lines else ""
    return apple, tail


def strip_shard_seed(tests: str) -> str:
    """Remove native-cache and base-seeding workflow lines from numbered test shard jobs."""
    for step in (NATIVE_CACHE_STEP, SEED_STEP):
        if (start := tests.find(step)) >= 0:
            tests = tests[:start] + tests[step_end(tests, start + len(step)) :]
    tests = SEED_BUN_IF.sub(lambda match: match[1] + PLAIN_BUN_IF, tests, count=1)
    return tests.replace(NATIVE_DATA_DIR_ENV, "")


def strip_local_stack_caches(tools: str) -> str:
    """Remove gate-job mise/native caches and seed Bun guard from generated local-stack jobs."""
    if (start := tools.find(MISE_CACHE_STEP)) >= 0:
        tools = tools[:start] + tools[step_end(tools, start + len(MISE_CACHE_STEP)) :]
    return strip_shard_seed(tools)


def strip_step_cache_guards(step: str) -> str:
    """Remove cache-hit env lines and install guard from a step template slice."""
    step = step.replace(MISE_CACHE_HIT_ENV, "").replace(NATIVE_DATA_DIR_ENV, "")
    return GUARDED_INSTALL_LINE.sub(r"\1\2 &&", step)


def migrate_permissions(content: str) -> str:
    if SHARE_STEP in content and "\n  actions:" not in content:
        content = content.replace(
            "  contents: read\n", "  contents: read\n" + ACTIONS_PERMISSION, 1
        )
    if "\n  pull-requests:" not in content:
        content = content.replace(CHECKS_PERMISSION, CHECKS_PERMISSION + PERMISSIONS, 1)
    return content


def migrate_docs_token(content: str) -> str:
    """mise reads GITHUB_TOKEN, not GH_TOKEN; without it runners hit the anonymous limit."""
    start = content.find(DOCS_STEP)
    end = content.find("      - ", start + 1)
    step = content[start:end]
    if start < 0 or end < 0 or "GITHUB_TOKEN:" in step or IMPACT_TOKEN not in step:
        return content
    step = step.replace(IMPACT_TOKEN, IMPACT_TOKEN + MISE_TOKEN, 1)
    return content[:start] + step + content[end:]


def drop_tool_cache(content: str) -> str:
    """Remove the old generated hard-eng-tools cache step."""
    start = content.find("      - name: Cache native tool downloads\n")
    if start < 0:
        return content
    end = content.find("\n      - ", start + 1) + 1 or len(content)
    step = content[start:end]
    if "uses: actions/cache@" not in step or "hard-eng-tools" not in step:
        return content
    return content[:start] + content[end:]


def migrate_gate_record(template: str, content: str) -> str:
    """Give the first check run of a generated workflow the template's record of passed gates: restored before it, saved after it (also after a failure or a carried base cache), and shared from PR runs."""
    if RECORD_STEP not in template or CHECKS_STEP not in content:
        return content
    if RECORD_STEP in content and SAVE_STEP in content:
        return with_base_cache_sharing(template, content)
    old = "      - name: Keep the record of passed gates\n"
    if (found := content.find(old)) >= 0:
        content = content[:found] + content[step_end(content, found + len(old)) :]
    content = without_record(content)
    restore = template[template.index(RECORD_STEP) : template.index(CHECKS_STEP)]
    save = template.index(SAVE_STEP)
    tail = (
        step_end(template, template.index(SHARE_STEP) + len(SHARE_STEP))
        if SHARE_STEP in template
        else step_end(template, save + len(SAVE_STEP))
    )
    save_step = template[save:tail]
    start = content.index(CHECKS_STEP)
    end = step_end(content, start + len(CHECKS_STEP))
    return content[:start] + restore + content[start:end] + save_step + content[end:]


def with_base_cache_sharing(template: str, content: str) -> str:
    """Add base-branch gate-cache sharing to workflows that already hold Restore and Save."""
    add_share = SHARE_STEP in template and SHARE_STEP not in content
    content = with_store_skip(content, add_base_cache=add_share)
    if not add_share:
        return content
    share = template.index(SHARE_STEP)
    share_step = template[share : step_end(template, share + len(SHARE_STEP))]
    position = 0
    while (found := content.find(SAVE_STEP, position)) >= 0:
        end = step_end(content, found + len(SAVE_STEP))
        content = content[:end] + share_step + content[end:]
        position = end + len(share_step)
    return content


def _insert_env_lines(step: str, lines: tuple[str, ...]) -> str:
    if "        env:\n" not in step:
        return step
    missing = "".join(line for line in lines if line not in step)
    if not missing:
        return step
    env_start = step.index("        env:\n") + len("        env:\n")
    cursor = env_start
    while cursor < len(step) and step[cursor:].startswith("          "):
        next_line = step.find("\n", cursor)
        cursor = len(step) if next_line < 0 else next_line + 1
    return step[:cursor] + missing + step[cursor:]


def _guard_step_install(job: str, heading: str, *, include_native: bool) -> str:
    start = job.find(heading)
    if start < 0:
        return job
    end = step_end(job, start + len(heading))
    extra = (
        (MISE_CACHE_HIT_ENV, NATIVE_DATA_DIR_ENV)
        if include_native
        else (MISE_CACHE_HIT_ENV,)
    )
    step = _insert_env_lines(job[start:end], extra)
    step = BARE_INSTALL_LINE.sub(r'\1{ [ "$MISE_CACHE_HIT" = true ] || \2; } &&', step)
    step = UNPREFIXED_EXEC_LINE.sub(r"\1MISE_FETCH_REMOTE_VERSIONS_CACHE=1h \2", step)
    return job[:start] + step + job[end:]


def _strip_impact_cache(job: str) -> str:
    if (start := job.find(MISE_CACHE_STEP)) < 0:
        return job
    block = job[start : step_end(job, start + len(MISE_CACHE_STEP))]
    if "steps.impact.outputs.tools" not in block:
        return job
    job = strip_local_stack_caches(job)
    for heading in (DOCS_STEP, CHECKS_STEP):
        if (step_start := job.find(heading)) >= 0:
            end = step_end(job, step_start + len(heading))
            job = (
                job[:step_start]
                + strip_step_cache_guards(job[step_start:end])
                + job[end:]
            )
    return job


def _migrate_job(
    job: str,
    sdk_block: str,
    native_block: str,
    setup_if: str,
    seed_block: str,
) -> str:
    if (
        "        id: impact\n" not in job
        or SETUP_BUN not in job
        or CHECKS_STEP not in job
    ):
        return job
    if DYNAMIC_SDK_TOOLS not in job:
        return _strip_impact_cache(job)
    is_shard = '--shard "$SHARD"' in job
    if MISE_CACHE_STEP not in job:
        job = job.replace(SETUP_BUN, sdk_block + SETUP_BUN, 1)
    if not is_shard:
        if NATIVE_CACHE_STEP not in job and native_block:
            job = job.replace(SETUP_BUN, native_block + SETUP_BUN, 1)
        job = OLD_BUN_IF.sub(lambda match: match[1] + setup_if, job, count=1)
        if SEED_STEP not in job and seed_block:
            bun_start = job.index(SETUP_BUN)
            bun_end = step_end(job, bun_start + len(SETUP_BUN))
            job = job[:bun_end] + seed_block + job[bun_end:]
    for heading in (DOCS_STEP, CHECKS_STEP):
        job = _guard_step_install(job, heading, include_native=not is_shard)
    return job


def migrate_mise_cache(template: str, content: str) -> str:
    """Add MISE_DATA_DIR/installs and native-tool caching with cache-hit install skipping to generated jobs."""
    if MISE_CACHE_STEP not in template or SETUP_BUN not in template:
        return content
    cache_start = template.index(MISE_CACHE_STEP)
    sdk_block = template[
        cache_start : step_end(template, cache_start + len(MISE_CACHE_STEP))
    ]
    native_block = ""
    if (native_start := template.find(NATIVE_CACHE_STEP)) >= 0:
        native_block = template[
            native_start : step_end(template, native_start + len(NATIVE_CACHE_STEP))
        ]
    bun_start = template.index(SETUP_BUN, cache_start)
    bun_end = step_end(template, bun_start + len(SETUP_BUN))
    setup_if = next(
        (
            line
            for line in template[bun_start:bun_end].splitlines(keepends=True)
            if line.startswith("        if:")
        ),
        "",
    )
    seed_block = ""
    if (seed_start := template.find(SEED_STEP)) >= 0:
        seed_block = template[
            seed_start : step_end(template, seed_start + len(SEED_STEP))
        ]
    return "".join(
        _migrate_job(job, sdk_block, native_block, setup_if, seed_block)
        for job in JOB_BOUNDARY.split(content)
    )


def _mapping_pairs(
    node: yaml.MappingNode,
) -> dict[str, tuple[yaml.ScalarNode, yaml.Node]]:
    import yaml

    return {
        key.value: (key, value)
        for key, value in node.value
        if isinstance(key, yaml.ScalarNode)
    }


def required_caller_permissions(content: str) -> tuple[tuple[str, str], ...]:
    """Read permissions declared in hard-eng.yml that sibling caller workflows must also grant."""
    if not content or "permissions" not in content:
        return ()
    import yaml

    try:
        loaded = yaml.safe_load(content)
    except yaml.YAMLError:
        return ()
    if not isinstance(loaded, dict):
        return ()
    declared: set[str] = set()
    mappings: list[object] = [loaded.get("permissions")]
    jobs = loaded.get("jobs")
    if isinstance(jobs, dict):
        mappings.extend(
            job.get("permissions") for job in jobs.values() if isinstance(job, dict)
        )
    for mapping in mappings:
        if isinstance(mapping, dict):
            declared.update(
                scope
                for scope, level in mapping.items()
                if isinstance(scope, str) and level in {"read", "write"}
            )
    return tuple(
        (scope, line) for scope, line in CALLER_PERMISSION_LINES if scope in declared
    )


def _flow_entry_text(text: str, key: yaml.Node, value: yaml.Node, limit: int) -> str:
    entry = (
        f"{text[key.start_mark.index : key.end_mark.index]}: "
        f"{text[value.start_mark.index : value.end_mark.index]}"
    )
    nl = text.find("\n", value.end_mark.index)
    tail_end = min(limit, nl) if nl >= 0 else limit
    tail = text[value.end_mark.index : tail_end]
    if "#" in tail:
        entry += " " + tail[tail.index("#") :].rstrip("\r")
    return entry


def _flow_comment_suffix(
    text: str, colon: int, value: yaml.MappingNode, end_no_eol: int
) -> str:
    head = text[colon + 1 : value.start_mark.index].split("\n", 1)[0].rstrip("\r")
    tail = text[value.end_mark.index : end_no_eol].rstrip("\r")
    parts = [part[part.index("#") :] for part in (head, tail) if "#" in part]
    return (" " + " ".join(parts)) if parts else ""


def _permission_edit(
    text: str,
    key: yaml.ScalarNode,
    value: yaml.MappingNode,
    missing: list[tuple[str, str]],
    child_indent: str,
    parent_flow: bool,
    eol: str,
) -> tuple[int, int, str]:
    if not value.flow_style and value.value:
        last_key, last_val = value.value[-1]
        indent = " " * last_key.start_mark.column
        nl = text.find("\n", last_val.end_mark.index)
        added = "".join(f"{indent}{line}{eol}" for _, line in missing)
        return (
            (nl + 1, nl + 1, added) if nl >= 0 else (len(text), len(text), eol + added)
        )
    if parent_flow:
        bare = ", ".join(f"{scope}: read" for scope, _ in missing)
        if not value.value:
            return value.start_mark.index, value.end_mark.index, f"{{ {bare} }}"
        at = value.value[-1][1].end_mark.index
        return at, at, f", {bare}"
    colon = text.index(":", key.end_mark.index)
    nl = text.find("\n", value.end_mark.index)
    end_no_eol = (
        nl - 1 if nl > 0 and text[nl - 1] == "\r" else nl if nl >= 0 else len(text)
    )
    entries = [
        _flow_entry_text(
            text,
            entry_key,
            entry_val,
            value.value[index + 1][0].start_mark.index
            if index + 1 < len(value.value)
            else value.end_mark.index,
        )
        for index, (entry_key, entry_val) in enumerate(value.value)
    ]
    entries.extend(line for _, line in missing)
    comment = _flow_comment_suffix(text, colon, value, end_no_eol)
    block = comment + eol + eol.join(f"{child_indent}{line}" for line in entries)
    return colon + 1, end_no_eol, block


def _job_permission_target(
    job_key: yaml.Node,
    job_node: yaml.MappingNode,
    top_perms: tuple[yaml.ScalarNode, yaml.Node] | None,
    top_step: int,
    root_flow: bool,
) -> tuple[yaml.ScalarNode, yaml.MappingNode, str, bool] | None:
    import yaml

    pairs = _mapping_pairs(job_node)
    uses = pairs.get("uses")
    if (
        uses is None
        or not isinstance(uses[1], yaml.ScalarNode)
        or uses[1].value != CALLER_WORKFLOW
    ):
        return None
    if (job_perms := pairs.get("permissions")) is not None:
        key, val = job_perms
        step = max(key.start_mark.column - job_key.start_mark.column, 2)
        indent = " " * (key.start_mark.column + step)
        parent_flow = bool(job_node.flow_style)
    elif top_perms is not None:
        key, val = top_perms
        indent = " " * (key.start_mark.column + max(top_step, 2))
        parent_flow = root_flow
    else:
        return None
    if isinstance(val, yaml.MappingNode) and val.start_mark.index >= key.end_mark.index:
        return key, val, indent, parent_flow
    return None


def _caller_targets(
    root: yaml.MappingNode,
) -> list[tuple[yaml.ScalarNode, yaml.MappingNode, str, bool]]:
    import yaml

    top = _mapping_pairs(root)
    jobs_entry = top.get("jobs")
    if jobs_entry is None or not isinstance(jobs_entry[1], yaml.MappingNode):
        return []
    jobs = jobs_entry[1]
    top_step = (
        2
        if jobs.flow_style or not jobs.value
        else max(jobs.value[0][0].start_mark.column, 2)
    )
    top_perms = top.get("permissions")
    seen: set[int] = set()
    targets: list[tuple[yaml.ScalarNode, yaml.MappingNode, str, bool]] = []
    for job_key, job_node in jobs.value:
        if not isinstance(job_node, yaml.MappingNode):
            continue
        target = _job_permission_target(
            job_key, job_node, top_perms, top_step, bool(root.flow_style)
        )
        if target is not None and target[0].start_mark.index not in seen:
            seen.add(target[0].start_mark.index)
            targets.append(target)
    return targets


def migrate_caller_permissions(
    content: str, required: tuple[tuple[str, str], ...]
) -> str:
    """Add missing Hard Eng read permissions to explicit permissions mappings of caller workflows."""
    if not required or CALLER_WORKFLOW not in content:
        return content
    import yaml

    try:
        root = yaml.compose(content)
    except yaml.YAMLError:
        return content
    if not isinstance(root, yaml.MappingNode):
        return content
    eol = "\r\n" if "\r\n" in content else "\n"
    edits: list[tuple[int, int, str]] = []
    for key, value, indent, parent_flow in _caller_targets(root):
        existing = {
            entry_key.value
            for entry_key, _ in value.value
            if isinstance(entry_key, yaml.ScalarNode)
        }
        missing = [(scope, line) for scope, line in required if scope not in existing]
        if missing:
            edits.append(
                _permission_edit(content, key, value, missing, indent, parent_flow, eol)
            )
    for start, end, replacement in sorted(edits, reverse=True):
        content = content[:start] + replacement + content[end:]
    return content
