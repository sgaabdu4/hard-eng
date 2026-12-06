"""`live-change`: a checked bulk edit of live rows; a row outside the ID list that changes fails the run and the undo is printed."""

import json
import shlex
import subprocess
import tempfile
from argparse import Namespace
from pathlib import Path

LIVE_CHANGE_SECONDS = 600


class LiveChangeError(Exception):
    pass


def read_ids(path: Path) -> list[str]:
    """One ID on each line; blank lines and lines that start with # are skipped."""
    ids = [
        line.strip()
        for line in path.read_text().splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]
    if not ids:
        raise LiveChangeError(f"{path} lists no row ID")
    return ids


def _rows(output: str, key: str | None) -> dict[str, object]:
    try:
        data = json.loads(output)
    except ValueError as error:
        raise LiveChangeError(
            f"the snapshot command printed no JSON: {error}"
        ) from error
    if isinstance(data, dict):
        return {str(row_id): row for row_id, row in data.items()}
    if not isinstance(data, list) or not all(isinstance(row, dict) for row in data):
        raise LiveChangeError(
            "the snapshot command must print a JSON list of rows or an object of rows by ID"
        )
    rows: dict[str, object] = {}
    for row in data:
        name = key or ("$id" if "$id" in row else "id")
        if name not in row:
            raise LiveChangeError(f"a snapshot row has no '{name}' field; pass --key")
        rows[str(row[name])] = row
    return rows


def _run(command: str, root: Path) -> str:
    try:
        done = subprocess.run(
            shlex.split(command),
            cwd=root,
            capture_output=True,
            text=True,
            timeout=LIVE_CHANGE_SECONDS,
            check=False,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise LiveChangeError(f"`{command}` did not run: {error}") from error
    if done.returncode:
        raise LiveChangeError(
            f"`{command}` exited {done.returncode}: {done.stderr.strip() or done.stdout.strip()}"
        )
    return done.stdout


def changed_rows(before: dict[str, object], after: dict[str, object]) -> list[str]:
    """Each row ID that was added, removed or changed."""
    return sorted(
        row_id
        for row_id in before.keys() | after.keys()
        if before.get(row_id) != after.get(row_id)
    )


def undo_rows(before: dict[str, object], changed: list[str]) -> list[str]:
    """The value of each changed row before the change; `null` for a row that the change added."""
    return [
        json.dumps({"id": row_id, "before": before.get(row_id)}) for row_id in changed
    ]


def live_change(
    root: Path,
    ids_file: Path,
    snapshot: str,
    apply: str,
    *,
    yes: bool,
    key: str | None = None,
) -> int:
    """Without --yes, a dry run: show the listed rows and the command. With --yes: snapshot, apply, snapshot, compare."""
    ids = read_ids(ids_file)
    before = _rows(_run(snapshot, root), key)
    if missing := [row_id for row_id in ids if row_id not in before]:
        raise LiveChangeError(f"listed rows not in the snapshot: {', '.join(missing)}")
    folder = Path(tempfile.mkdtemp(prefix="hard-eng-live-change-"))
    (folder / "before.json").write_text(json.dumps(before, indent=2, sort_keys=True))
    if not yes:
        print(
            f"Dry run: {len(ids)} listed rows; the before snapshot is {folder / 'before.json'}."
        )
        for row_id in ids:
            print(json.dumps({"id": row_id, "row": before[row_id]}))
        print(f"Apply command, not run: {apply}")
        print("Run again with --yes to apply the change and compare the rows.")
        return 0
    return _apply_and_compare(root, ids, snapshot, apply, key, before, folder)


def _apply_and_compare(
    root: Path,
    ids: list[str],
    snapshot: str,
    apply: str,
    key: str | None,
    before: dict[str, object],
    folder: Path,
) -> int:
    try:
        _run(apply, root)
        failure = None
    except LiveChangeError as error:
        failure = str(error)
    try:
        after = _rows(_run(snapshot, root), key)
    except LiveChangeError as error:
        print(f"Failed: the second snapshot failed: {error}")
        print(f"Undo: put back the rows from {folder / 'before.json'}.")
        return 1
    (folder / "after.json").write_text(json.dumps(after, indent=2, sort_keys=True))
    changed = changed_rows(before, after)
    outside = [row_id for row_id in changed if row_id not in set(ids)]
    unchanged = [row_id for row_id in ids if row_id not in changed]
    print(f"Changed rows: {len(changed)}; snapshots in {folder}.")
    if unchanged:
        print(f"Listed rows that did not change: {', '.join(unchanged)}")
    if failure is None and not outside:
        print("Passed: only listed rows changed.")
        return 0
    if failure is not None:
        print(f"Failed: the apply command failed: {failure}")
    if outside:
        print(f"Failed: rows outside the list changed: {', '.join(outside)}")
    print("Undo: put back these values of each changed row:")
    for line in undo_rows(before, changed):
        print(line)
    return 1


def live_change_command(args: Namespace) -> int:
    """Run the commands in the current folder, as a person typing them would."""
    try:
        return live_change(
            Path.cwd(),
            Path(args.ids),
            args.snapshot,
            args.apply,
            yes=args.yes,
            key=args.key,
        )
    except (LiveChangeError, OSError) as error:
        print(f"live-change: {error}")
        return 1
