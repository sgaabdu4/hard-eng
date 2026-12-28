//! What a change adds to a whole Python project: unused code, copied code, files that import each other in a circle, and packages that the lists do not tell truly.

mod command;
mod language_repo;
mod scratch;
mod support;

use language_repo::{Repo, git, has, project, said, workflow};
use std::error::Error;
use std::fs;
use std::path::Path;
use support::write;

type Tested = Result<(), Box<dyn Error>>;

const MANIFEST: &str = "[project]\nname = \"shop\"\nversion = \"1\"\nrequires-python = \">=3.12\"\ndependencies = [\"httpx\"]\n";
const LOAD: &str = "\"\"\"Loads the prices.\"\"\"\n\nimport httpx\n\n\ndef load(address: str) -> str:\n    \"\"\"Give the text of the page.\"\"\"\n    return httpx.get(address)\n";
const MAIN: &str = "\"\"\"Starts the shop.\"\"\"\n\nfrom shop.load import load\n\nload(\"https://example.invalid\")\n";
const TOTAL: &str = "\n\ndef total(items: list[int]) -> int:\n    \"\"\"Add the items up.\"\"\"\n    result = 0\n    for item in items:\n        if item > 100:\n            result += item * 2\n        elif item > 50:\n            result += item + 7\n        elif item > 25:\n            result -= item - 3\n        else:\n            result += item\n    while result > 1000:\n        result = result // 2\n    if result % 2 == 0:\n        result = result + 1\n    return result\n\n\ntotal([1])\n";

fn package(repo: &Repo, name: &str, needs: &str) -> Tested {
    let mut lib = fs::read_dir(repo.root.join(".venv/lib"))?;
    let python = lib.next().ok_or("no Python in .venv")??.path();
    let place = python.join("site-packages").join(name);
    let place = place.strip_prefix(&repo.root)?.to_str().ok_or("no text")?;
    write(
        &repo.root,
        &format!("{place}/__init__.py"),
        "def get(address: str) -> str:\n    return address\n",
    )?;
    write(&repo.root, &format!("{place}/py.typed"), "")?;
    let about = format!("Metadata-Version: 2.1\nName: {name}\nVersion: 1.0\n{needs}");
    write(
        &repo.root,
        &format!("{place}-1.0.dist-info/METADATA"),
        &about,
    )?;
    write(
        &repo.root,
        &format!("{place}-1.0.dist-info/top_level.txt"),
        &format!("{name}\n"),
    )
}

/// A shop with one package from outside, which the folder of its packages holds.
fn shop(name: &str, more: &[(&str, &str)]) -> Result<Repo, Box<dyn Error>> {
    let files = [
        (".gitignore", ".venv/\n"),
        ("pyproject.toml", MANIFEST),
        ("src/shop/__init__.py", ""),
        ("src/shop/load.py", LOAD),
        ("src/shop/main.py", MAIN),
    ];
    let repo = project(name, &[&files, more].concat())?;
    let made = hard_eng::work::tool_command(Path::new("python3"), &repo.root)
        .args(["-m", "venv", "--without-pip", ".venv"])
        .output()?;
    assert!(made.status.success(), "{made:?}");
    package(&repo, "httpx", "")?;
    package(&repo, "boxes", "")?;
    Ok(repo)
}

fn passes(repo: &Repo) -> Tested {
    let heard = said(repo, "check", 0)?;
    has(&heard, &["0 failed"]);
    assert!(!heard.contains("not judged by"), "{heard}");
    Ok(())
}

#[test]
fn a_function_that_nothing_calls_is_stopped_and_one_that_is_called_is_not() -> Tested {
    let repo = shop("whole-unused", &[])?;
    let more =
        "\n\ndef save(address: str) -> str:\n    \"\"\"Give it back.\"\"\"\n    return address\n";
    write(&repo.root, "src/shop/load.py", &format!("{LOAD}{more}"))?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/load.py:11 unused-function", "nothing uses save"],
    );
    let main = MAIN.replace("import load\n", "import load, save\n");
    write(
        &repo.root,
        "src/shop/main.py",
        &format!("{main}save(\"https://example.invalid\")\n"),
    )?;
    passes(&repo)
}

/// #1967
#[test]
fn a_test_file_with_a_name_of_the_projects_own_is_used() -> Tested {
    let settings = "[pytest]\npython_files = test_*.py spec_*.py\n";
    let repo = shop("whole-own-names", &[("pytest.ini", settings)])?;
    let test = "def test_more() -> None:\n    assert 2 + 2 == 4\n";
    write(&repo.root, "spec_more.py", test)?;
    passes(&repo)
}

#[test]
fn the_last_call_that_goes_leaves_a_function_that_the_change_did_not_touch() -> Tested {
    let more = "\"\"\"Tells the price.\"\"\"\n\n\ndef price() -> int:\n    \"\"\"Give the price.\"\"\"\n    return 1\n\n\ndef old() -> int:\n    \"\"\"Give the old one.\"\"\"\n    return 2\n";
    let main = "\"\"\"Tells it.\"\"\"\n\nfrom shop.price import price\n\nprice()\n";
    let repo = shop(
        "whole-last-call",
        &[("src/shop/price.py", more), ("src/shop/tell.py", main)],
    )?;
    write(
        &repo.root,
        "src/shop/tell.py",
        "\"\"\"Tells it.\"\"\"\n\nprint(1)\n",
    )?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["src/shop/price.py:4 unused-function", "nothing uses price"],
    );
    assert!(!heard.contains("nothing uses old"), "{heard}");
    has(&heard, &["py-whole: 1 old finding"]);
    Ok(())
}

#[test]
fn code_that_a_framework_or_a_settings_file_starts_is_used() -> Tested {
    let start = ".github/workflows/start.yml";
    let first = workflow("run: echo first", "ubuntu-latest");
    let repo = shop("whole-framework", &[(start, &first)])?;
    let app = "\"\"\"The pages.\"\"\"\n\nfrom collections.abc import Callable\nfrom html.parser import HTMLParser\n\nPAGES: list[Callable[[], str]] = []\n\n\ndef page(one: Callable[[], str]) -> Callable[[], str]:\n    \"\"\"Keep the page.\"\"\"\n    PAGES.append(one)\n    return one\n\n\n@page\ndef first() -> str:\n    \"\"\"Give the first page.\"\"\"\n    return \"first\"\n\n\nclass Words(HTMLParser):\n    \"\"\"Reads a page.\"\"\"\n\n    def error(self) -> None:\n        \"\"\"Do nothing.\"\"\"\n\n\nWords().feed(\"\")\n\n\ndef serve() -> int:\n    \"\"\"Start it.\"\"\"\n    return 0\n";
    write(&repo.root, "src/shop/app.py", app)?;
    let heard = said(&repo, "check", 1)?;
    has(&heard, &["nothing uses serve"]);
    assert!(
        !heard.contains("nothing uses first") && !heard.contains("nothing uses error"),
        "{heard}"
    );
    let starts = workflow("run: uvicorn shop.app:serve", "ubuntu-latest");
    write(&repo.root, start, &starts)?;
    passes(&repo)
}

#[test]
fn a_private_function_that_only_a_test_calls_is_stopped() -> Tested {
    let repo = shop("whole-tests-only", &[])?;
    let more =
        "\n\ndef _twice(count: int) -> int:\n    \"\"\"Give two.\"\"\"\n    return count * 2\n";
    write(&repo.root, "src/shop/load.py", &format!("{LOAD}{more}"))?;
    write(
        &repo.root,
        "tests/test_load.py",
        "\"\"\"Tests.\"\"\"\n\nfrom shop.load import _twice\n\n\ndef test_twice() -> None:\n    \"\"\"Count.\"\"\"\n    assert _twice(2) == 4\n",
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/load.py:11 used-by-tests-only"],
    );
    Ok(())
}

#[test]
fn a_copy_of_code_is_stopped_and_an_old_copy_is_not() -> Tested {
    let one = format!("\"\"\"One.\"\"\"{TOTAL}");
    let repo = shop("whole-copies", &[("src/shop/one.py", &one)])?;
    let two = format!("\"\"\"Two.\"\"\"{TOTAL}");
    write(&repo.root, "src/shop/two.py", &two)?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/two.py:", "copied-code", "src/shop/one.py"],
    );
    git(&repo.root, &["add", "-A"])?;
    git(&repo.root, &["commit", "-q", "-m", "two"])?;
    let base = git(&repo.root, &["rev-parse", "HEAD"])?;
    let repo = Repo { base, ..repo };
    write(
        &repo.root,
        "src/shop/two.py",
        &two.replace("total([1])", "total([1, 2])"),
    )?;
    passes(&repo)
}

/// Files that start in the same way hold no code that one place could own.
#[test]
fn an_equal_start_an_equal_list_of_parameters_and_an_equal_test_are_no_copies() -> Tested {
    let start = "\"\"\"Runs once a day.\n\nSample input:\nNONE\n\"\"\"\n\nimport json\nimport os\nimport sys\nfrom datetime import datetime, timedelta, timezone\nfrom json import JSONDecodeError\nfrom pathlib import Path\nfrom typing import TYPE_CHECKING, Any, Final, Literal, Protocol\n\ntry:\n    import yaml\nexcept ImportError:\n    yaml = None\n\nif TYPE_CHECKING:\n    from collections.abc import Iterable\n\nlogger = os.environ.get(\"LOGGER\")\n\n";
    let used = "print(json, os, sys, datetime, timedelta, timezone, JSONDecodeError, Path, Any, Final, Literal, Protocol)\n";
    let head = "    name: str,\n    street: str,\n    city: str,\n    country: str | None = None,\n    phone: str | None = None,\n    mail: str | None = None,\n    language: str | None = None,\n    size: int | None = None,\n    weight: int | None = None,\n) -> str:\n";
    let file = |name: &str, body: &str| {
        format!(
            "{start}\ndef {name}(\n{head}    return {body}\n\n\n{used}print({name}(\"a\", \"b\", \"c\"))\n"
        )
    };
    let all = "f\"{name}{street}{city}{country}{phone}{mail}{language}{size}{weight}\"";
    let other =
        "\" \".join(map(str, [weight, size, language, mail, phone, country, city, street, name]))";
    let repo = shop(
        "whole-equal-starts",
        &[("src/shop/one.py", &file("one", all))],
    )?;
    write(&repo.root, "src/shop/two.py", &file("two", other))?;
    let tests = format!(
        "\"\"\"Tests.\"\"\"{}",
        TOTAL.replace("def total", "def test_total")
    );
    write(&repo.root, "tests/test_one.py", &tests)?;
    write(&repo.root, "tests/test_two.py", &tests)?;
    let heard = said(&repo, "check", 1)?;
    assert!(!heard.contains("copied-code"), "{heard}");
    Ok(())
}

#[test]
fn equal_decorators_over_two_functions_are_a_copy() -> Tested {
    let rows: String = (0..12)
        .map(|row| format!("        {row}: {{\"description\": \"answer {row}\"}},\n"))
        .collect();
    let file = |name: &str| {
        format!(
            "\"\"\"Asks.\"\"\"\n\nfrom shop.web import route\n\n\n@route(\n    {{\n{rows}    }}\n)\ndef {name}() -> str:\n    \"\"\"Answer.\"\"\"\n    return \"{name}\"\n"
        )
    };
    let web = "\"\"\"Web.\"\"\"\n\n\ndef route(answers: object) -> object:\n    \"\"\"Route.\"\"\"\n    return answers\n";
    let repo = shop("whole-decorators", &[("src/shop/one.py", &file("one"))])?;
    write(&repo.root, "src/shop/web.py", web)?;
    write(&repo.root, "src/shop/two.py", &file("two"))?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/two.py:", "copied-code", "src/shop/one.py"],
    );
    Ok(())
}

/// The import does not hide the table beside it.
#[test]
fn equal_work_beside_an_import_is_a_copy() -> Tested {
    let rows = |row: &dyn Fn(u32) -> String| (0..12).map(row).collect::<String>();
    let colors = (0..30)
        .map(|row| format!("    COLOR_{row} = \"#ff00{row}\"\n"))
        .collect::<String>();
    let table = rows(&|row| format!("        \"row {row}\": {row},\n"));
    let words = rows(&|row| format!("    line {row} of the text\n"));
    let bodies = [
        format!("try:\n    import yaml\n\n{colors}except ImportError:\n    yaml = None\n"),
        format!(
            "try:\n    import yaml\n\n    TABLE = {{\n{table}    }}\nexcept ImportError:\n    TABLE = None\n"
        ),
        format!(
            "try:\n    import yaml\n\n    SQL = \"\"\"\n{words}    \"\"\"\nexcept ImportError:\n    SQL = \"\"\n"
        ),
        format!(
            "if (\n    __name__\n{}):\n    import yaml\nelse:\n    yaml = None\n",
            rows(&|row| format!("    and len(__name__) > {row}\n"))
        ),
    ];
    let name = |side: &str, body: usize| format!("src/shop/{side}{body}.py");
    let file =
        |side: &str, body: &str| format!("\"\"\"Asks {side}.\"\"\"\n\n{body}\nprint(\"{side}\")\n");
    let repo = shop("whole-beside", &[])?;
    for (at, body) in bodies.iter().enumerate() {
        write(&repo.root, &name("one", at), &file("one", body))?;
        write(&repo.root, &name("two", at), &file("two", body))?;
    }
    let heard = said(&repo, "check", 1)?;
    for at in 0..bodies.len() {
        let two = name("two", at);
        let named = |line: &str| line.starts_with(&two) && line.contains("copied-code");
        assert!(heard.lines().any(named), "{two}\n{heard}");
    }
    Ok(())
}

#[test]
fn files_that_import_each_other_in_a_circle_are_stopped_also_through_two_folders() -> Tested {
    let give = |name: &str| {
        format!(
            "\"\"\"Gives.\"\"\"\n\n\ndef {name}() -> int:\n    \"\"\"Give.\"\"\"\n    return 1\n\n\n{name}()\n"
        )
    };
    let files = [
        ("src/shop/a/__init__.py", String::new()),
        ("src/shop/a/x.py", give("give_x")),
        ("src/shop/a/y.py", give("give_y")),
        ("src/shop/b/__init__.py", String::new()),
        ("src/shop/b/w.py", give("give_w")),
        (
            "src/shop/b/z.py",
            "\"\"\"Asks.\"\"\"\n\nfrom shop.a.x import give_x\n\ngive_x()\n".to_owned(),
        ),
    ];
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(at, text)| (*at, text.as_str()))
        .collect();
    let repo = shop("whole-circles", &files)?;
    let asks = "\"\"\"Asks.\"\"\"\n\nfrom shop.b.w import give_w\n\ngive_w()\n";
    write(&repo.root, "src/shop/a/ask.py", asks)?;
    has(
        &said(&repo, "check", 1)?,
        &[
            "src/shop/a/ask.py:3 import-circle",
            "src/shop/a → src/shop/b → src/shop/a",
        ],
    );
    fs::remove_file(repo.root.join("src/shop/a/ask.py"))?;
    write(
        &repo.root,
        "src/shop/b/ask.py",
        &asks
            .replace("shop.b.w", "shop.a.y")
            .replace("give_w", "give_y"),
    )?;
    passes(&repo)
}

#[test]
fn a_package_that_is_used_but_not_listed_and_one_that_is_listed_but_not_used_are_stopped() -> Tested
{
    let repo = shop("whole-packages", &[])?;
    let asks = "\"\"\"Asks.\"\"\"\n\nimport boxes\n\nboxes.get(\"\")\n";
    write(&repo.root, "src/shop/ask.py", asks)?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/ask.py:3 package-not-listed", "boxes"],
    );
    let both = MANIFEST.replace("[\"httpx\"]", "[\"httpx\", \"boxes\"]");
    write(&repo.root, "pyproject.toml", &both)?;
    passes(&repo)?;
    fs::remove_file(repo.root.join("src/shop/ask.py"))?;
    has(
        &said(&repo, "check", 1)?,
        &["pyproject.toml:5 package-not-used", "boxes"],
    );
    // httpx can use it when it is there, so the list is where the project asks for it.
    package(
        &repo,
        "httpx",
        "Provides-Extra: old\nRequires-Dist: boxes; extra == \"old\"\n",
    )?;
    passes(&repo)
}

#[test]
fn a_package_that_the_project_uses_unlisted_already_stops_no_new_file() -> Tested {
    let asks = "\"\"\"Asks.\"\"\"\n\nimport boxes\n\nboxes.get(\"\")\n";
    let repo = shop("whole-old-package", &[("src/shop/ask.py", asks)])?;
    write(&repo.root, "src/shop/again.py", asks)?;
    has(&said(&repo, "check", 0)?, &["py-whole: 1 old finding"]);
    let own = asks.replace("import boxes", "import parcels");
    write(
        &repo.root,
        "src/shop/again.py",
        &own.replace("boxes.get", "parcels.get"),
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/again.py:3 package-not-listed"],
    );
    Ok(())
}

#[test]
fn a_script_that_lists_its_own_packages_needs_no_other_list() -> Tested {
    let repo = shop("whole-script", &[])?;
    let asks = "\"\"\"Asks.\"\"\"\n\nimport boxes\n\nboxes.get(\"\")\n";
    let list = "# /// script\n# dependencies = [\"boxes\"]\n# ///\n";
    write(&repo.root, "scripts/ask.py", asks)?;
    has(&said(&repo, "check", 1)?, &["package-not-listed"]);
    write(&repo.root, "scripts/ask.py", &format!("{list}{asks}"))?;
    let heard = said(&repo, "check", 0)?;
    has(&heard, &["0 failed"]);
    Ok(())
}

#[test]
fn a_value_for_the_object_of_another_package_is_used_and_an_own_one_is_not() -> Tested {
    let repo = shop("whole-attributes", &[])?;
    let text = "\"\"\"Holds.\"\"\"\n\nimport httpx\n\nhttpx.timeout = 3\n\n\nclass Box:\n    \"\"\"Holds one.\"\"\"\n\n    def __init__(self) -> None:\n        \"\"\"Start.\"\"\"\n        self.size = 1\n\n\nBox()\n";
    write(&repo.root, "src/shop/box.py", text)?;
    let heard = said(&repo, "check", 1)?;
    has(
        &heard,
        &["src/shop/box.py:13 unused-attribute", "nothing uses size"],
    );
    assert!(!heard.contains("nothing uses timeout"), "{heard}");
    Ok(())
}

#[test]
fn a_switch_off_in_a_comment_or_in_the_settings_hides_nothing() -> Tested {
    let repo = shop("whole-switch-offs", &[])?;
    let asks = "\"\"\"Asks.\"\"\"\n\nimport boxes  # deptry: ignore\n\nboxes.get(\"\")\n";
    write(&repo.root, "src/shop/ask.py", asks)?;
    let settings = "\n[tool.deptry]\nignore = [\"DEP003\"]\n";
    write(
        &repo.root,
        "pyproject.toml",
        &format!("{MANIFEST}{settings}"),
    )?;
    has(
        &said(&repo, "check", 1)?,
        &["src/shop/ask.py:3 package-not-listed"],
    );
    Ok(())
}

#[test]
fn a_field_that_is_read_as_a_whole_and_a_parameter_that_another_part_asks_for_are_used() -> Tested {
    let repo = shop("whole-usual", &[])?;
    let usual = r#""""Holds the rows."""

import json
import signal
import sys
from abc import ABC, abstractmethod
from collections.abc import Callable
from dataclasses import asdict, dataclass
from enum import Enum
from types import TracebackType
from typing import NamedTuple, Protocol, Self, TypedDict


class Row(TypedDict):
    first_name: str


class Color(Enum):
    RED = "red"
    BLUE = "blue"


@dataclass
class Box:
    wide: int


class Size(NamedTuple):
    tall: int
    deep: int


class Store(Protocol):
    def save(self, key: str, value: str) -> None: ...


class Base(ABC):
    @abstractmethod
    def draw(self, scale: int) -> None:
        """Draw it."""


class Dot(Base):
    def draw(self, scale: int) -> None:
        print("dot")


class Empty:
    def save(self, key: str, value: str) -> None:
        print("nothing")

    def __enter__(self) -> Self:
        return self

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None) -> None:
        print("closed")


def stop(signum: int, frame: object) -> None:
    sys.exit(0)


def show(number: int, name: str) -> None:
    print(name)


def each(call: Callable[[int, str], None], store: Store) -> None:
    call(1, "one")
    store.save("a", "b")


signal.signal(signal.SIGTERM, stop)
row: Row = json.loads(sys.argv[2])
print(row["first_name"], Color(sys.argv[1]), json.dumps(asdict(Box(1))))
one, two = Size(1, 2)
print(one, two)
Dot().draw(1)
with Empty() as empty:
    each(show, empty)
"#;
    write(&repo.root, "src/shop/rows.py", usual)?;
    let heard = language_repo::run(&repo, "check")?;
    let heard = String::from_utf8([heard.stdout, heard.stderr].concat())?;
    assert!(!heard.contains("nothing uses"), "{heard}");
    let more = "\n\nclass Plain:\n    size: int = 1\n\n\ndef lone(text: str, extra: int) -> None:\n    print(text)\n\n\nlone(\"a\", 1)\nprint(Plain())\n";
    write(&repo.root, "src/shop/rows.py", &format!("{usual}{more}"))?;
    has(
        &said(&repo, "check", 1)?,
        &["nothing uses size", "nothing uses extra"],
    );
    Ok(())
}
