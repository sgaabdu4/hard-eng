"""Select PR attachments from declared, inspected visual comparison evidence."""

import fnmatch
import re
import shutil
from pathlib import Path
from urllib.parse import urlparse

BEFORE_AFTER_LABEL = re.compile(r"(?m)^\s*(?:Before|After):")
UI_APPEARANCE_UNCHANGED = re.compile(
    r"^UI appearance: unchanged(?:[ \t]*—[ \t]*(.*))?$", re.MULTILINE
)

_ASSET_URL = r"https://github\.com/user-attachments/assets/[^)\s?#]+"
_BEFORE = re.compile(
    rf"^\s*Before:\s*!\[[^\]\r\n]*\]\(({_ASSET_URL})\)\s*$",
    re.MULTILINE,
)
_AFTER = re.compile(
    rf"^\s*After:\s*!\[[^\]\r\n]*\]\(({_ASSET_URL})\)\s*$",
    re.MULTILINE,
)
_RAW_BEFORE = re.compile(
    rf"^[ \t]*Before:[ \t]*\r?\n(?:[ \t]*\r?\n)*[ \t]*({_ASSET_URL})[ \t]*\r?$",
    re.MULTILINE,
)
_RAW_AFTER = re.compile(
    rf"^[ \t]*After:[ \t]*\r?\n(?:[ \t]*\r?\n)*[ \t]*({_ASSET_URL})[ \t]*\r?$",
    re.MULTILINE,
)


_GL_UPLOAD_ABS = r"https://[^/\s?#]+/(?:[^)\s?#]+/)?(?:-/project/\d+/)?uploads/[0-9a-f]{32}/[^)\s?#]+"
_GL_UPLOAD_REL = r"/(?:-/project/\d+/)?uploads/[0-9a-f]{32}/[^)\s?#]+"
_GL_UPLOAD_URL = rf"(?:{_GL_UPLOAD_ABS}|{_GL_UPLOAD_REL})"
_GL_BEFORE = re.compile(
    rf"^\s*Before:\s*!\[[^\]\r\n]*\]\(({_GL_UPLOAD_URL})\)\s*$",
    re.MULTILINE,
)
_GL_AFTER = re.compile(
    rf"^\s*After:\s*!\[[^\]\r\n]*\]\(({_GL_UPLOAD_URL})\)\s*$",
    re.MULTILINE,
)
_GL_RAW_BEFORE = re.compile(
    rf"^[ \t]*Before:[ \t]*\r?\n(?:[ \t]*\r?\n)*[ \t]*({_GL_UPLOAD_URL})[ \t]*\r?$",
    re.MULTILINE,
)
_GL_RAW_AFTER = re.compile(
    rf"^[ \t]*After:[ \t]*\r?\n(?:[ \t]*\r?\n)*[ \t]*({_GL_UPLOAD_URL})[ \t]*\r?$",
    re.MULTILINE,
)


def _resolve_gitlab_urls(
    urls: list[str], gitlab_host: str, gitlab_project: str | None
) -> list[str]:
    host = gitlab_host.lower().removesuffix(":443")
    resolved: list[str] = []
    for url in urls:
        if url.startswith("/-/project/"):
            resolved.append(f"https://{host}{url}")
        elif url.startswith("/uploads/"):
            proj = f"/{gitlab_project.strip('/')}" if gitlab_project else ""
            resolved.append(f"https://{host}{proj}{url}")
        elif url.lower().startswith("https://"):
            parsed = urlparse(url)
            url_host = parsed.netloc.lower().removesuffix(":443")
            if url_host == host:
                resolved.append(f"https://{host}{parsed.path}")
    return resolved


def attachment_urls(
    body: str,
    paths: list[str],
    patterns: list[str],
    *,
    gitlab_host: str | None = None,
    gitlab_project: str | None = None,
    gitlab: tuple[str, str | None] | None = None,
) -> list[str]:
    if gitlab is not None:
        gitlab_host, gitlab_project = gitlab
    if not any(
        fnmatch.fnmatchcase(path, pattern) for path in paths for pattern in patterns
    ):
        return []
    unchanged = UI_APPEARANCE_UNCHANGED.findall(body)
    if unchanged:
        if (
            len(unchanged) != 1
            or not unchanged[0].strip()
            or BEFORE_AFTER_LABEL.search(body)
        ):
            raise ValueError(
                "Unchanged UI requires one comparison note and no Before/After attachments"
            )
        return []
    if gitlab_host is not None:
        before = _resolve_gitlab_urls(
            _GL_BEFORE.findall(body) + _GL_RAW_BEFORE.findall(body),
            gitlab_host,
            gitlab_project,
        )
        after = _resolve_gitlab_urls(
            _GL_AFTER.findall(body) + _GL_RAW_AFTER.findall(body),
            gitlab_host,
            gitlab_project,
        )
    else:
        before = _BEFORE.findall(body) + _RAW_BEFORE.findall(body)
        after = _AFTER.findall(body) + _RAW_AFTER.findall(body)
    urls = before + after
    if not before or len(before) != len(after) or len(set(urls)) != len(urls):
        upload_hint = (
            "Upload with GitLab MR attachments or `glab api -X POST projects/:id/uploads -F file=@<path>` "
            "and place the returned `/uploads/...` links under `Before:`/`After:` with "
            "`glab mr update <iid> --description-file <body.md>` (`glab mr update --attach` appends unlabelled links at the end) "
            if gitlab_host is not None
            else "Upload with `gh pr edit <url> --body-file <body.md> --attach <before> --attach <after>` "
        )
        raise ValueError(
            "UI changes require distinct Before and After attachments or an explained unchanged appearance. "
            "The body needs a `Before:` line and an `After:` line, each followed by its image or video "
            "(a local path in the body file before `--attach`, or an uploaded asset). "
            "An `--attach` with no labelled local reference appends unlabelled images that do not count. "
            + upload_hint
            + "(he-ship checks: UI evidence in the PR)"
        )
    return urls


def after_attachment_count(
    body: str, gitlab: tuple[str, str | None] | None = None
) -> int:
    """Number of unique labelled After attachments in the body, even when Before is missing."""
    if gitlab is not None:
        urls = _resolve_gitlab_urls(
            _GL_AFTER.findall(body) + _GL_RAW_AFTER.findall(body),
            gitlab[0],
            gitlab[1],
        )
    else:
        urls = _AFTER.findall(body) + _RAW_AFTER.findall(body)
    return len(dict.fromkeys(urls))


def later_base_commits(
    root: Path, merged: str, base_ref: str, head: str, digests: set[str]
) -> tuple[list[str], list[str]]:
    """The commits of the capture and look records of the After images (by digest) that delivered also judges."""
    from look_records import on_branch, record_heads
    from ui_proof import browser_record_files
    from update import COMMIT_ID

    taken = {
        str(record.get("commit"))
        for _, record in browser_record_files(root)
        if record.get("sha256") in digests
    }
    judged: list[str] = []
    refused: list[str] = []
    for commit in sorted(
        name
        for name in taken | record_heads(root, digests)
        if COMMIT_ID.fullmatch(name)
    ):
        if commit in (merged, head) or on_branch(root, commit, merged):
            continue
        if not on_branch(root, merged, commit):
            refused.append(
                f"The capture at {commit[:12]} is not judged: it is not a commit that holds the merge commit ({merged[:12]})."
            )
        elif not on_branch(root, commit, f"refs/remotes/origin/{base_ref}"):
            refused.append(
                f"The capture at {commit[:12]} is not judged: it is not on the remote base branch ({base_ref})."
            )
        else:
            judged.append(commit)
    return judged, refused


def kept_captures(root: Path, head: str) -> Path | None:
    """The folder of the capture records that ready kept for this head, when ready kept any."""
    from challenge import store

    folder = store(root, head, "browser")
    return folder if folder.is_dir() else None


def keep_captures(root: Path, head: str, digests: list[str], plan_text: str) -> None:
    """Keep the capture records that ready judged for this head where every checkout of the repository finds them: every width of each capture set of an After image, and both sets of the plan's unchanged pair."""
    from challenge import store
    from ui_proof import (
        CAPTURE_NAME,
        UNCHANGED_LINE,
        _stem,
        browser_record_files,
        reference_section,
    )

    items = browser_record_files(root)
    stems = {_stem(record) for _, record in items if record["sha256"] in digests}
    if pair := UNCHANGED_LINE.match(reference_section(plan_text)):
        stems |= {
            name[1]
            for link in (pair[1], pair[2])
            if (name := CAPTURE_NAME.fullmatch(Path(link).name))
        }
    folder = store(root, head, "browser")
    if folder.is_dir():
        shutil.rmtree(folder)
    for path, record in items:
        if _stem(record) in stems:
            folder.mkdir(parents=True, exist_ok=True)
            (folder / path.name).write_bytes(path.read_bytes())
