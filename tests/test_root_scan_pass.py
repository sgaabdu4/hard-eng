"""The root scan layout reads the repository file list once, however many packages the root scan shares with their own scans."""

from collections.abc import Iterator
from pathlib import Path
from typing import override

import hot_paths
from hot_paths import Reach


class CountingList(list[str]):
    passes = 0

    @override
    def __iter__(self) -> Iterator[str]:
        type(self).passes += 1
        return super().__iter__()


class CountingSet(set[str]):
    passes = 0

    @override
    def __iter__(self) -> Iterator[str]:
        type(self).passes += 1
        return super().__iter__()


def test_the_root_scan_layout_reads_the_file_list_and_the_shebang_candidates_once(
    tmp_path: Path,
) -> None:
    packages = [f"pkg{number}" for number in range(6)]
    reach = Reach()
    reach.names = CountingList(
        name
        for package in packages
        for name in (f"{package}/lib/main.dart", f"{package}/tool", f"{package}/a.py")
    )
    reach.heads = CountingSet(f"{package}/tool" for package in packages)
    reach.suffixes = {".dart", ".py", ""}
    for package in packages:
        (tmp_path / package).mkdir()
        (tmp_path / package / "tool").write_text("#!/usr/bin/env python3\n")
    covered = {tmp_path / package: frozenset({"p/python"}) for package in packages}
    CountingList.passes = CountingSet.passes = 0
    cuts = hot_paths._child_cuts(tmp_path, tmp_path, reach, covered, {"p/python"})
    assert CountingList.passes == 1
    assert CountingSet.passes <= 1
    assert set(cuts) == set(covered)
    assert all(cut is not None for cut in cuts.values())
