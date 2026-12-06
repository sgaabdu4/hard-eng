"""A branch that drops a failed reply from an outside service with no log or alert fails the whole-project check."""

import subprocess
import sys
from pathlib import Path

import pytest
from conftest import SOURCE, init
from silent_drops import silent_drop_hits
from whole_project import validate_whole_project


def hits(source: str, name: str = "src/worker.ts") -> list[str]:
    return silent_drop_hits({name: source}, [name])


@pytest.mark.parametrize(
    ("source", "name"),
    [
        (
            "const reply = await fetch(url);\nif (!reply.ok) return;\nuse(reply);",
            "src/worker.ts",
        ),
        (
            "const reply = await fetch(url);\nif (reply.status >= 400) {\n  continue;\n}",
            "src/worker.ts",
        ),
        (
            "fetch(url).then(async (reply) => {\n  if (!reply.ok) return null;\n});",
            "src/worker.ts",
        ),
        (
            "final reply = await http.post(uri);\nif (reply.statusCode != 200) return null;",
            "lib/worker.dart",
        ),
        (
            "reply = requests.get(url)\nif not reply.ok:\n    return None\n",
            "app/worker.py",
        ),
        (
            "reply = client.post(url)\nif reply.status_code >= 400:\n    pass\n",
            "app/worker.py",
        ),
    ],
    ids=[
        "js-return",
        "js-status-continue",
        "js-then",
        "dart",
        "python-ok",
        "python-status",
    ],
)
def test_a_failed_reply_dropped_with_no_log_fails(source: str, name: str) -> None:
    found = hits(source, name)
    assert len(found) == 1
    assert "drops the failed reply with no log or alert" in found[0]


@pytest.mark.parametrize(
    ("source", "name"),
    [
        (
            "const reply = await fetch(url);\nif (!reply.ok) {\n  logger.warn('refused', reply.status);\n  return null;\n}",
            "src/worker.ts",
        ),
        (
            "const reply = await fetch(url);\nif (!reply.ok) throw new Error(String(reply.status));",
            "src/worker.ts",
        ),
        (
            "const reply = await fetch(url);\nif (!reply.ok) return { error: reply.status };",
            "src/worker.ts",
        ),
        ("const parsed = parse(text);\nif (!parsed.ok) return null;", "src/worker.ts"),
        (
            "const reply = await fetch(url);\n}\n\nfunction other(reply) {\n  if (!reply.ok) return;\n}",
            "src/worker.ts",
        ),
        (
            "const reply = await fetch(url);\nif (reply.status === 404) return null;",
            "src/worker.ts",
        ),
        (
            (
                "final reply = await http.post(uri);\nif (reply.statusCode == 400) return null;\n"
                "if (reply.statusCode != 200) throw Failure(reply.statusCode);"
            ),
            "lib/worker.dart",
        ),
        (
            "reply = requests.get(url)\nif not reply.ok:\n    log.warning('refused')\n    return None\n",
            "app/worker.py",
        ),
        (
            "const reply = await fetch(url);\nif (!reply.ok) return;",
            "src/worker.test.ts",
        ),
        (
            "parsed = parse(text)\nif not parsed.ok:\n    return None\n",
            "app/worker.py",
        ),
        (
            "def cached(key):\n    entry = cache.get(key)\n    if not entry.ok:\n        return None\n    return entry\n",
            "app/worker.py",
        ),
        (
            (
                "def fetch(url):\n    reply = requests.get(url)\n    reply.raise_for_status()\n    return reply\n\n\n"
                "def keep(reply):\n    if not reply.ok:\n        return None\n    return reply\n"
            ),
            "app/worker.py",
        ),
    ],
    ids=[
        "logged",
        "thrown",
        "error-passed-on",
        "not-an-http-reply",
        "reply-from-another-function",
        "not-found-is-an-answer",
        "one-named-code-is-an-answer",
        "python-logged",
        "test-file",
        "python-not-an-http-reply",
        "python-cache-get",
        "python-reply-from-another-function",
    ],
)
def test_a_failed_reply_that_is_logged_or_passed_on_passes(
    source: str, name: str
) -> None:
    assert hits(source, name) == []


def test_the_whole_project_check_names_the_silent_drop(tmp_path: Path) -> None:
    root = tmp_path / "project"
    init(root)
    (root / "src").mkdir()
    worker = root / "src/worker.ts"
    worker.write_text(
        "export async function send(url: string) {\n"
        "  const reply = await fetch(url);\n"
        "  if (!reply.ok) throw new Error(String(reply.status));\n"
        "}\n"
    )
    validate_whole_project(root)
    worker.write_text(
        worker.read_text().replace("throw new Error(String(reply.status))", "return")
    )
    with pytest.raises(ValueError, match="Silent drop of a failed reply"):
        validate_whole_project(root)


def test_a_brace_language_change_loads_no_python_parser(tmp_path: Path) -> None:
    """A TS change with a failure check runs the scan without importing `ast`."""
    source = tmp_path / "worker.ts"
    source.write_text("const reply = await fetch(url);\nif (!reply.ok) return;\n")
    program = (
        "import sys\n"
        f"sys.path.insert(0, {str(SOURCE / '.hooks')!r})\n"
        "import silent_drops\n"
        f"text = open({str(source)!r}).read()\n"
        "hits = silent_drops.silent_drop_hits({'src/worker.ts': text}, ['src/worker.ts'])\n"
        "print(len(hits), 'ast' in sys.modules)\n"
    )
    done = subprocess.run(
        [sys.executable, "-c", program], capture_output=True, text=True, check=True
    )
    assert done.stdout.split() == ["1", "False"]
