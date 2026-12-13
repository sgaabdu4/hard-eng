"""Migrate installed GitHub workflows to share base gate caches and cache mise tool installs."""

from __future__ import annotations

import json
import os
import re
import sys
from contextlib import redirect_stdout, suppress
from pathlib import Path

from ci_jobs import (
    IMPACT_TOKEN,
    JOB_BOUNDARY,
    PERMISSIONS,
    STORE_SKIP,
    LanguageFilter,
    already_grouped,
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
BUN_IF_LINE = re.compile(
    r"(?m)^(      - uses: oven-sh/setup-bun@[^\n]*\n)        if: [^\n]*\n"
)
OLD_BUN_IF = re.compile(
    r"(?m)^(      - uses: oven-sh/setup-bun@[^\n]*\n)        if: steps\.impact\.outputs\.proven != 'true'\n"
)
BARE_INSTALL_LINE = re.compile(
    r'(?m)^(          )(bun x --package="\$MISE_PACKAGE" mise --no-config install [^\n]+) &&$'
)
UNPREFIXED_EXEC_LINE = re.compile(
    r'(?m)^(          )(bun x --package="\$MISE_PACKAGE" mise --no-config exec )'
)
BASE_CACHE_CLAUSE = "steps.impact.outputs.base_cache == 'true'"
MISE_TOKEN = "          GITHUB_TOKEN: ${{ github.token }}\n"
ACTIONS_PERMISSION = (
    "  actions: read # Carry the merged PR's gate cache onto the base branch.\n"
)
CHECKS_PERMISSION = (
    "  checks: read # Verify the upstream release for scaffold-only updates.\n"
)


def mise_store_kept() -> bool:
    runner_temp = os.environ.get("RUNNER_TEMP")
    mise_data = os.environ.get("MISE_DATA_DIR")
    return bool(
        runner_temp
        and mise_data
        and not Path(mise_data).resolve().is_relative_to(Path(runner_temp).resolve())
    )


def _proven_selected(root: Path, base: str) -> tuple[list[Group], list[Group]]:
    from gate_config import affected_groups, parse_config

    with redirect_stdout(sys.stderr), suppress(OSError, ValueError):
        config = parse_config(
            (root / "hard-eng.gates.json").read_text(), require_impact_review=False
        )
        groups: list[Group] = [
            *config["packages"],
            {"path": ".", "checks": config["shared"]},
        ]
        return affected_groups(root, groups, base), groups
    return [], []


def proven_outputs(
    root: Path,
    base: str,
    shard: str | None,
    languages: LanguageFilter,
    carried: bool,
    kept_store: bool,
    mise_kept: bool,
    is_shard: bool,
    is_impact: bool,
) -> tuple[bool, str]:
    """Compute Swift apple flag and seed-tool outputs for a proven CI push."""
    lines: list[str] = []
    if carried:
        lines.append("base_cache=true")
    apple = False
    if os.environ.get("GITHUB_EVENT_NAME") == "push" and (
        not kept_store or not mise_kept
    ):
        selected, groups = _proven_selected(root, base)
        apple = not kept_store and has_swift(selected)
        if selected and not mise_kept and not is_shard and not is_impact:
            from ci_setup import impact_tools
            from tool_setup import required_packages

            needed = language_groups(selected, languages)
            if shard is not None:
                from shards import shard_groups

                needed = shard_groups(needed, shard)
            with redirect_stdout(sys.stderr), suppress(OSError, ValueError):
                seed = impact_tools(root, needed, groups)
                native = required_packages(root, needed, include_uv=False)
                if seed:
                    lines.append("tools=" + " ".join(seed))
                    if bun := bootstrap_bun(seed):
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
    tests = BUN_IF_LINE.sub(lambda match: match[1] + PLAIN_BUN_IF, tests, count=1)
    return tests.replace(NATIVE_DATA_DIR_ENV, "")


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


def _save_condition_with_base_cache(
    source: str, condition: str, style: str | None
) -> str:
    condition = condition.strip()
    wrapped = condition.startswith("${{") and condition.endswith("}}")
    inner = condition[3:-2].strip() if wrapped else condition
    suffix = f" && {STORE_SKIP}"
    has_store = inner.endswith(suffix)
    core = inner[: -len(suffix)].strip() if has_store else inner
    grouped = core if already_grouped(core) else f"({core})"
    joined = f"({grouped} || {BASE_CACHE_CLAUSE})" + (suffix if has_store else "")
    written = f"${{{{ {joined} }}}}" if wrapped else joined
    tail = source[len(source.rstrip()) :]
    return (json.dumps(written) if style else written) + tail


def _migrate_save_conditions(text: str) -> str:
    import yaml

    save_name = SAVE_STEP.partition("name: ")[2].strip()
    try:
        root = yaml.compose(text)
    except yaml.YAMLError:
        return text
    nodes: list[yaml.Node] = [root] if root else []
    edits: list[tuple[int, int, str]] = []
    while nodes:
        node = nodes.pop()
        if isinstance(node, yaml.SequenceNode):
            nodes.extend(node.value)
        elif isinstance(node, yaml.MappingNode):
            nodes.extend(value for _, value in node.value)
            pairs = {
                key.value: (key, value)
                for key, value in node.value
                if isinstance(key, yaml.ScalarNode)
            }
            named = pairs.get("name")
            found = pairs.get("if")
            if (
                named
                and found
                and isinstance(named[1], yaml.ScalarNode)
                and named[1].value == save_name
                and isinstance(found[1], yaml.ScalarNode)
                and BASE_CACHE_CLAUSE not in found[1].value
            ):
                start, end = found[1].start_mark.index, found[1].end_mark.index
                edits.append(
                    (
                        start,
                        end,
                        _save_condition_with_base_cache(
                            text[start:end], found[1].value, found[1].style
                        ),
                    )
                )
    for start, end, value in sorted(edits, reverse=True):
        text = text[:start] + value + text[end:]
    return text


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
    content = with_store_skip(content)
    if SHARE_STEP not in template or SHARE_STEP in content:
        return content
    share = template.index(SHARE_STEP)
    share_step = template[share : step_end(template, share + len(SHARE_STEP))]
    content = _migrate_save_conditions(content)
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
        or "          SDK_TOOLS:" not in job
    ):
        return job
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
