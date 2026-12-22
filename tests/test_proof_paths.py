"""A proof is kept only when the install that the key judged is the one that the run uses, from any process folder (#1634)."""

import os
import shutil
import subprocess
from collections.abc import Callable
from pathlib import Path

import proof_packages
import pytest
from test_plan_order import write
from test_proof_kept import LOCKS, RECORDS, Case, dart_records
from test_proof_packages import TOOLS, _packages


@pytest.fixture
def case(
    repository: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Callable[[str], Case]:
    """A project whose check starts in another folder, with installed packages of its own."""

    def make(language: str) -> Case:
        project = Case(repository, language, monkeypatch, tmp_path / "tools")
        _packages(project)
        shutil.copytree(repository / "app", tmp_path / "decoy/app")
        monkeypatch.chdir(tmp_path / "decoy")
        return project

    return make


def test_the_link_check_judges_only_an_absolute_path_of_the_checkout(
    case: Callable[[str], Case],
) -> None:
    root = case("dart").repo
    covered = proof_packages.Covered(root)
    assert covered.real(root / "app/lib/..") == root / "app"
    for path in (Path("app"), root.parent / "outside", root / "linked/../repo/app"):
        os.chdir(root)
        with pytest.raises(proof_packages.Unnamed):
            covered.real(path)


@pytest.mark.parametrize("language", LOCKS)
def test_a_relative_checkout_path_keeps_no_result(
    case: Callable[[str], Case], language: str
) -> None:
    project = case(language)
    project.repo = Path(os.path.relpath(project.repo))
    assert [project.check(), project.check()] == [True, True]


@pytest.mark.parametrize("language", LOCKS)
def test_a_relative_folder_of_programs_keeps_no_result(
    case: Callable[[str], Case], language: str
) -> None:
    project = case(language)
    project.patch.setenv("PATH", f"{os.environ['PATH']}{os.pathsep}early")
    assert [project.check(), project.check()] == [True, True]


CACHE = "../cache/hosted/pub.dev/path-1.0.0"
ADDRESSES = {
    "absolute": ("file://{}", True),
    "absolute with one slash": ("file:{}", False),
    "absolute with no scheme": ("{}", False),
    "of a host": ("file://localhost{}", False),
    "relative": (f"../../{CACHE}", False),
    "relative with a dot": (f"./../../{CACHE}", False),
    "a variable": ("$PUB_CACHE/hosted/pub.dev/path-1.0.0", False),
}
HOSTED = ("a folder", "a link to outside", "a link to inside")


@pytest.mark.parametrize("kind", HOSTED)
@pytest.mark.parametrize("name", ADDRESSES)
def test_only_an_absolute_address_of_a_real_hosted_package_keeps_the_result(
    case: Callable[[str], Case], name: str, kind: str
) -> None:
    project = case("dart")
    place = Path(os.path.normpath(project.repo / CACHE))
    place.parent.mkdir(parents=True)
    if kind == HOSTED[0]:
        place.mkdir()
    else:
        side = project.repo.parent if kind == HOSTED[1] else project.repo
        (side / "held").mkdir()
        place.symlink_to(side / "held")
    text, absolute = ADDRESSES[name]
    write(project.repo, RECORDS, dart_records(path=text.format(place)))
    kept = absolute and kind == HOSTED[0]
    assert [project.check(), project.check()] == [True, not kept]


TAIL = "cache/hosted/pub.dev/path-1.0.0"
RAW = {
    "plain text": (f"file:///my.-_~!$&'()*+,;=:@{TAIL}", True),
    "an encoded space": (f"file:///my%20{TAIL}", False),
    "an encoded slash": ("file:///cache/hosted/pub.dev%2Fpath-1.0.0", False),
    "an encoded slash in small letters": (
        "file:///cache/hosted/pub.dev%2fpath-1.0.0",
        False,
    ),
    "an encoded slash at the start": (f"file:///%2F{TAIL}", False),
    "an encoded slash at the end": (f"file:///{TAIL}%2F", False),
    "an encoded slash before the last one": (f"file:///{TAIL}%2F/", False),
    **{
        f"the escape {escape}": (f"file:///a{escape}b/{TAIL}", False)
        for escape in ("%00", "%FF", "%80", "%C0%AF")
    },
    "an encoded colon": (f"file%3A///{TAIL}", False),
    "an encoded colon in small letters": (f"file%3a///{TAIL}", False),
    "an encoded letter": (f"%66ile:///{TAIL}", False),
    "encoded slashes": (f"file%3A%2F%2F%2F{TAIL}", False),
    "a part that goes up": (f"file:///x/../{TAIL}", False),
    "an encoded part that goes up": (f"file:///x/%2e%2e/{TAIL}", False),
    "a backslash": (f"file:///x\\{TAIL}", False),
    "a query": (f"file:///x?/{TAIL}", False),
    "a fragment": (f"file:///x#/{TAIL}", False),
}


@pytest.mark.parametrize("name", RAW)
def test_the_address_of_a_hosted_package_is_read_as_the_record_holds_it(
    case: Callable[[str], Case], name: str
) -> None:
    """Dart reads an encoded scheme as a relative address, refuses an encoded slash, and resolves the parts of the text before it follows a link."""
    project = case("dart")
    address, kept = RAW[name]
    write(project.repo, RECORDS, dart_records(path=address))
    assert [project.check(), project.check()] == [True, not kept]


@pytest.mark.parametrize("linked", [False, True], ids=["real", "linked"])
def test_a_relative_package_cache_of_the_real_dart_keeps_no_result(
    case: Callable[[str], Case], linked: bool
) -> None:
    """`dart pub get` writes a relative address for a relative `PUB_CACHE`; without Dart, the same records are written by hand."""
    project = case("dart")
    app, cache = project.repo / "app", project.repo / ".pub-cache"
    spec = "name: {}\nversion: 1.0.0\nenvironment:\n  sdk: ^3.5.0\n"
    held = (
        project.repo.parent / "held" if linked else cache / "hosted/pub.dev/path-1.0.0"
    )
    write(held, "pubspec.yaml", spec.format("path"))
    if linked:
        (cache / "hosted/pub.dev").mkdir(parents=True)
        (cache / "hosted/pub.dev/path-1.0.0").symlink_to(held)
    write(cache, "hosted-hashes/pub.dev/path-1.0.0.sha256", "0" * 64)
    write(app, "pubspec.yaml", spec.format("app") + "dependencies:\n  path: 1.0.0\n")
    if tool := TOOLS["dart"]:
        (project.repo / LOCKS["dart"]).unlink()
        project.patch.setenv("PUB_CACHE", "../.pub-cache")
        command = [tool, "pub", "get", "--offline"]
        subprocess.run(command, cwd=app, check=True, capture_output=True)
    else:
        address = "../../.pub-cache/hosted/pub.dev/path-1.0.0"
        write(project.repo, RECORDS, dart_records(path=address))
    assert '"../../.pub-cache/' in (project.repo / RECORDS).read_text()
    assert [project.check(), project.check()] == [True, True]
