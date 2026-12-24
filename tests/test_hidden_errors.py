"""The review asks one question about an added line that hides the error of an outside call, and asks nothing else (#1840)."""

from pathlib import Path

import challenge
import challenge_bundle
import pytest
from conftest import commit, git
from test_challenge_closing_scope import save_checked_review

ASKED = "Answer one more question in this review."

PRICES = """export function readPrices(path: string): Prices {
  try {
    const value: unknown = JSON.parse(readFileSync(path, "utf8"));
    return isPrices(value) ? value : {};
  } catch {
    // A shop without a price file still opens.
    return {};
  }
}
"""
ROW = """export async function findInvite(id: string) {
  try {
    const row = await db.getRow({ id });
    return row ? toInvite(row) : null;
  } catch {
    return null;
  }
}
"""


def prompt_after(branch: Path, name: str, text: str) -> str:
    path = branch / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    head = commit(branch, "change")
    return challenge.prompt_for(branch, git(branch, "merge-base", "HEAD", "main"), head)


@pytest.mark.parametrize(
    ("name", "text", "line"),
    [
        ("src/prices.ts", PRICES, 5),
        ("src/invite.ts", ROW, 5),
        (
            "src/team.tsx",
            "export const load = () =>\n  tables\n    .listRows({ id })\n    .then(show)\n    .catch(() => undefined);\n",
            5,
        ),
        (
            "src/status.js",
            "const status = await ai.setup().catch((error) => {\n  return false;\n});\n",
            1,
        ),
        (
            "lib/email.dart",
            "Future<String?> email(String id) async {\n  try {\n    final row = await db.getRow(id);\n    return row.data['email'];\n  } on FormatException {\n    return null;\n  } on AppwriteException catch (_) {\n    return null;\n  }\n}\n",
            7,
        ),
        (
            "lib/watch.dart",
            "Future<void> watch() async {\n  try {\n    await alarms.checkIn();\n  } catch (_) {}\n}\n",
            4,
        ),
        (
            "app/names.py",
            "def names(client):\n    try:\n        return client.get('/names').json()\n    except Exception:\n        return []\n",
            4,
        ),
        (
            "src/user.ts",
            "try {\n  await api.get<Record<string, Set<string>>>(url);\n} catch (error: any) {\n  return { messages: [] as any[] };\n}\n",
            3,
        ),
        (
            "src/near.ts",
            "const store = await closestStore(place).catch((e: unknown): Store | null => null);\n",
            1,
        ),
        (
            "lib/mail.dart",
            "Future<List> mail() {\n  return dio.get<Map<String, dynamic>>(url).catchError((_) {\n    return Future.value([]);\n  });\n}\n",
            2,
        ),
        (
            "app/size.py",
            "import subprocess\n\n\ndef size():\n    try:\n        return int(subprocess.run(['du'], check=True, capture_output=True).stdout)\n    except (OSError, ValueError):\n        ...\n",
            7,
        ),
        (
            "app/group.py",
            "\ufeffdef group(path):\n    try:\n        return path.read_text().split()\n    except* OSError:\n        pass\n",
            4,
        ),
        (
            "src/list.ts",
            "export const list = () =>\n  load().catch(function () {\n    return Promise.resolve(new Map<string, number[]>());\n  });\n",
            2,
        ),
        (
            "app/rows.py",
            "async def rows(store):\n    for part in store.parts:\n        try:\n            yield await store.load(part)\n        except OSError:\n            continue\n",
            5,
        ),
    ],
)
def test_the_review_asks_about_an_added_hidden_error(
    branch: Path, name: str, text: str, line: int
) -> None:
    prompt = prompt_after(branch, name, text)
    assert prompt.count(ASKED) == 1
    assert f"into an empty or fixed result: {name}:{line}." in prompt


@pytest.mark.parametrize(
    ("name", "text"),
    [
        (
            "src/parse.ts",
            "export function parse(text: string) {\n  try {\n    return JSON.parse(text);\n  } catch {\n    return null;\n  }\n}\n",
        ),
        (
            "src/link.ts",
            "export function host(text: string) {\n  try {\n    return new URL(text).host;\n  } catch {\n    return null;\n  }\n}\n",
        ),
        (
            "src/draft.ts",
            "try {\n  localStorage.setItem(key, draft);\n} catch {}\n",
        ),
        ("src/route.ts", "const body = await request.json().catch(() => null);\n"),
        (
            "src/commit.ts",
            "try {\n  await db.updateTransaction({ id, rollback: true });\n} catch {}\n",
        ),
        (
            "src/log.ts",
            "try {\n  await db.getRow(id);\n} catch (error) {\n  report(error);\n  return null;\n}\n",
        ),
        (
            "src/tell.ts",
            "try {\n  return await db.getRow(id);\n} catch {\n  return { state: 'failed' };\n}\n",
        ),
        (
            "src/pass.ts",
            "const reply = await load().catch((problem) => problem);\n",
        ),
        ("src/next.ts", "await load(id).catch(next);\n"),
        (
            "src/play.ts",
            "setReady(true)\nvideo.play().catch(() => undefined)\n",
        ),
        (
            "app/deep.py",
            "try:\n    open('a')\nexcept OSError:\n    return "
            + "+".join("1" * 5000)
            + "\n",
        ),
        (
            "lib/parse.dart",
            "Future<int?> size() async {\n  try {\n    return int.parse(await store.read('size'));\n  } on FormatException {\n    return null;\n  }\n}\n",
        ),
        (
            "app/settings.py",
            "def settings(path):\n    try:\n        return path.read_text()\n    except FileNotFoundError:\n        return ''\n",
        ),
        ("app/broken.py", "try:\n    client.get(\nexcept Exception:\n    pass\n"),
        ("tests/invite.test.ts", ROW),
        ("docs/invite.md", ROW),
    ],
)
def test_the_review_asks_nothing_about_other_code(
    branch: Path, name: str, text: str
) -> None:
    assert ASKED not in prompt_after(branch, name, text)
    head, point = git(branch, "rev-parse", "HEAD"), git(branch, "rev-parse", "main")
    assert challenge_bundle.more(branch, [], point, head) == ""


def test_an_old_hidden_error_is_asked_only_when_its_handler_changes(
    branch: Path,
) -> None:
    git(branch, "checkout", "-q", "main")
    (branch / "invite.ts").write_text(ROW)
    commit(branch, "old code")
    git(branch, "checkout", "-q", "-B", "feature")
    assert ASKED not in prompt_after(branch, "invite.ts", ROW + "export {};\n")
    changed = ROW.replace("return null;\n  }\n}", "return undefined;\n  }\n}")
    assert "fixed result: invite.ts:6." in prompt_after(branch, "invite.ts", changed)


def test_a_later_round_asks_only_about_the_new_hidden_error(branch: Path) -> None:
    prompt_after(branch, "old.ts", ROW)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    save_checked_review(branch, (head, point), "VERDICT: clean")
    later = prompt_after(branch, "new.ts", ROW)
    assert "This is a delta round." in later
    assert "fixed result: new.ts:5." in later
    head = git(branch, "rev-parse", "HEAD")
    save_checked_review(branch, (head, point), "VERDICT: clean")
    assert ASKED not in prompt_after(branch, "app.py", "value = 3\n")


@pytest.mark.parametrize(
    ("repair", "line"),
    [(ROW, 5), (ROW.replace("catch {", "catch (problem) {"), 6)],
)
def test_a_repair_that_hides_the_error_is_asked_on_its_first_changed_line(
    branch: Path, repair: str, line: int
) -> None:
    told = ROW.replace("catch {", "catch (problem) {")
    told = told.replace("return null;\n  }\n}", "throw problem;\n  }\n}")
    prompt_after(branch, "invite.ts", told)
    head = git(branch, "rev-parse", "HEAD")
    point = git(branch, "merge-base", "HEAD", "main")
    save_checked_review(
        branch, (head, point), f"invite.ts:{line}: must fix: x\nVERDICT: findings"
    )
    later = prompt_after(branch, "invite.ts", repair)
    assert f"fixed result: invite.ts:{line}." in later


def test_many_hidden_errors_are_cut_to_twenty_places(branch: Path) -> None:
    prompt = prompt_after(branch, "many.ts", ROW * 23)
    places = prompt.partition("fixed result: ")[2].partition(". Can")[0]
    assert places.count("many.ts:") == 20
    assert places.endswith(" and 3 more")
