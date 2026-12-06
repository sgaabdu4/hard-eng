"""Backend query names and silent reply drops in the sources that `source_scan.reply_candidates` picked: a local check passes the changed ones, and the full check in CI every owned one."""

import re
from pathlib import Path

QUERY_MARK = re.compile(r"Query\.|\.\s*from\(\s*['\"]")
FAILURE_MARK = re.compile(
    r"\.ok\s*[):]|\.ok\s*(?:===?|is)\s*(?:false|False)"
    r"|\.status(?:Code|_code)?\s*(?:>=?\s*(?:400|399)|!==?\s*200)"
)


def scan_kinds(
    root: Path, own: dict[str, str], every: dict[str, str] | None = None
) -> list[tuple[str, list[str]]]:
    """Each scan's header and hits. A scan module loads only for a file that holds its query call or failure check. A caller that passes `every` read every file and dropped generated ones; without it, a hit in a generated file is dropped."""
    queried = {name: text for name, text in own.items() if QUERY_MARK.search(text)}
    failing = {name: text for name, text in own.items() if FAILURE_MARK.search(text)}
    found: list[tuple[str, list[str]]] = []
    if queried:
        from backend_queries import (
            BACKEND_QUERY_HEADER,
            backend_query_hits,
            schema_texts,
        )

        schemas = schema_texts(root, queried, every)
        hits = backend_query_hits(schemas | queried, list(queried))
        found.append((BACKEND_QUERY_HEADER, hits))
    if failing:
        from silent_drops import SILENT_DROP_HEADER, silent_drop_hits

        found.append((SILENT_DROP_HEADER, silent_drop_hits(failing, list(failing))))
    if every is not None or not any(hits for _, hits in found):
        return found
    from generated_marks import generated_sources

    hit = [
        name
        for name in own
        if any(line.startswith(f"{name}:") for _, hits in found for line in hits)
    ]
    skipped = generated_sources(root, hit)
    return [
        (header, [line for line in hits if line.partition(":")[0] not in skipped])
        for header, hits in found
    ]


def scan_refusal(root: Path, own: dict[str, str]) -> None:
    """The quick check refuses a changed source that names an unknown backend field or drops a failed reply."""
    blocks = [
        "\n".join([header, *(f"  {hit}" for hit in hits)])
        for header, hits in scan_kinds(root, own)
        if hits
    ]
    if blocks:
        raise ValueError("\n".join(blocks))
