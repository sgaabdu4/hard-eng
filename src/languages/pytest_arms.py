"""Tells which lines ran, which lines can run, and on which lines a function was entered, for each given file."""

import json
import sys
from pathlib import Path
from types import CodeType

from coverage import CoverageData


def lines_of(code):
    found = {line for *_, line in code.co_lines() if line}
    for one in code.co_consts:
        if isinstance(one, CodeType):
            found |= lines_of(one)
    return found


def told(data, path):
    arcs = data.arcs(path) or []
    return {
        "can": sorted(lines_of(compile(Path(path).read_bytes(), path, "exec"))),
        "ran": sorted({line for arc in arcs for line in arc if line > 0}),
        "entered": sorted({-first for first, line in arcs if first < 0 < line}),
    }


def main(source, target, *files):
    data = CoverageData(source)
    data.read()
    measured = data.measured_files()
    text = json.dumps({path: told(data, path) for path in files if path in measured})
    Path(target).write_text(text, encoding="utf-8")


main(*sys.argv[1:])
