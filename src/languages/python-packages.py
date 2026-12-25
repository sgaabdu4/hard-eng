"""Asks deptry for the packages of the project in this folder that the lists do not tell truly, as JSON."""

import json
import re
import sys
import tomllib
from importlib import metadata
from pathlib import Path

sys.excepthook = lambda kind, error, _: print(f"{kind.__name__}: {error}", file=sys.stderr)

# Python itself has the reader that deptry asks for.
sys.modules["tomli"] = tomllib

import deptry.config  # noqa: E402
from deptry.exceptions import DependencySpecificationNotFoundError  # noqa: E402
from deptry.utils import load_pyproject_toml  # noqa: E402

# These say where the packages are listed. Each other setting would leave a finding out.
PLACES = {
    "experimental_namespace_package",
    "known_first_party",
    "non_dev_dependency_groups",
    "optional_dependencies_dev_groups",
    "package_module_name_map",
    "pep621_dev_dependency_groups",
    "requirements_files",
    "requirements_files_dev",
}


def plain(name):
    return re.sub(r"[-_.]+", "-", name).lower()


def settings(path):
    table = load_pyproject_toml(path)
    own = table.get("tool", {}).get("deptry", {})
    own = {key: value for key, value in own.items() if key in PLACES}
    return {"tool": {"deptry": own}}


def lists_elsewhere():
    """The manifest names a project and leaves its packages to `requirements.txt`."""
    table = load_pyproject_toml(Path("pyproject.toml")) if Path("pyproject.toml").is_file() else {}
    project = table.get("project")
    is_other = {"poetry", "pdm", "uv"} & set(table.get("tool", {}))
    return (
        project is not None
        and not is_other
        and not {"dependencies", "optional-dependencies"} & set(project)
        and Path("requirements.txt").is_file()
    )


def asked_for():
    """The packages that an installed one can use when they are there."""
    found = {}
    for one in metadata.distributions():
        name = plain(one.metadata["Name"] or "")
        for needs in one.requires or []:
            needed = re.match(r"[\w.-]+", needs)
            if needed and plain(needed[0]) != name:
                found.setdefault(plain(needed[0]), []).append(name)
    return found


def main():
    report = Path(sys.argv[1])
    deptry.config.load_pyproject_toml = settings
    from deptry.cli import cli

    args = [".", "--no-ansi", "--json-output", str(report)]
    if lists_elsewhere():
        args += ["--config", "none.toml"]
    try:
        cli.main(args, standalone_mode=False)
    except DependencySpecificationNotFoundError:
        report.write_text("[]")
    except SystemExit as ended:
        if ended.code not in (0, 1, True, False, None):
            raise
    found = json.loads(report.read_text())
    json.dump({"found": found, "asked_for": asked_for()}, sys.stdout)


main()
