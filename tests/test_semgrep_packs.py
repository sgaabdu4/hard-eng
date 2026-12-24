"""#1178 and #1154: the security gate reads each registry pack from a pinned commit of the public rules repository, so a commit gives the same result on every day and machine, and the gate store key stays stable."""

import hashlib
import http.client
import io
import json
import tarfile
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import gate_cache
import pytest
import semgrep_packs
from hot_paths import pack_ids, pinned_scan, semgrep_options
from scan_findings import scan_unjudged

TOP = "semgrep-rules-0123"
FILES = {
    f"{TOP}/python/lang/a.yaml": "rules:\n- id: a\n  pattern: eval(...)\n  message: m\n  languages: [python]\n  severity: ERROR\n",
    f"{TOP}/python/lang/B.yml": "rules:\n- id: b\n  pattern: exec(...)\n  message: m\n  languages: [python]\n  severity: ERROR\n",
    f"{TOP}/python/lang/a.test.yaml": "rules: []\n",
}
IDS = ["python.lang.a.a", "python.lang.b.b"]
SCAN = ["uvx", "semgrep@1.187.0", "scan", "--config", "p/python", "--json", "."]


def archive(files: dict[str, str]) -> bytes:
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w:gz") as bundle:
        for name, text in files.items():
            body = text.encode()
            info = tarfile.TarInfo(name)
            info.size = len(body)
            bundle.addfile(info, io.BytesIO(body))
    return data.getvalue()


def built_rules() -> list[dict[str, object]]:
    import yaml

    rules = []
    for name, rule_id in (
        (f"{TOP}/python/lang/a.yaml", IDS[0]),
        (f"{TOP}/python/lang/B.yml", IDS[1]),
    ):
        rule = yaml.safe_load(FILES[name])["rules"][0]
        rules.append({**rule, "id": rule_id})
    return rules


@pytest.fixture
def pinned(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """A pin file for `p/python`, a local archive in place of GitHub, a fresh temp folder, and a registry that must not be read."""
    rules_hash = hashlib.sha256(
        json.dumps(built_rules(), sort_keys=True).encode()
    ).hexdigest()
    pins = tmp_path / "pins.json"
    pins.write_text(
        json.dumps(
            {
                "repository": "semgrep/semgrep-rules",
                "commit": "0123",
                "packs": {"p/python": {"sha256": rules_hash, "rules": IDS}},
            }
        )
    )
    fetched: list[str] = []

    def fake_archive(repository: str, commit: str) -> bytes:
        fetched.append(f"{repository}@{commit}")
        return archive(FILES)

    def no_registry(*_arguments: object) -> bytes:
        raise AssertionError("the registry was read")

    monkeypatch.setattr(semgrep_packs, "PINS", pins)
    monkeypatch.setattr(semgrep_packs, "FETCH_FAILED", {})
    monkeypatch.setattr(semgrep_packs, "archive", fake_archive)
    monkeypatch.setattr(gate_cache, "registry_pack", no_registry)
    monkeypatch.setattr(tempfile, "tempdir", str(tmp_path / "temp"))
    (tmp_path / "temp").mkdir()
    return fetched


def scanned(root: Path, command: list[str]) -> list[str]:
    group = {"path": ".", "checks": []}
    return pinned_scan(
        semgrep_options(
            root, group, {"name": "scan", "role": "custom", "command": []}, command
        )
    )


def config_of(command: list[str]) -> Path:
    return Path(command[command.index("--config") + 1])


def test_a_pinned_pack_becomes_a_local_file_with_the_pinned_hash(
    tmp_path: Path, pinned: list[str]
) -> None:
    command = scanned(tmp_path, SCAN)
    assert "p/python" not in command
    built = json.loads(config_of(command).read_text())["rules"]
    assert built == built_rules()
    assert pinned == ["semgrep/semgrep-rules@0123"]
    assert scanned(tmp_path, SCAN) == command
    assert pinned == ["semgrep/semgrep-rules@0123"]


def test_a_pack_whose_rules_differ_from_the_pin_fails(
    tmp_path: Path, pinned: list[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    name = f"{TOP}/python/lang/a.yaml"
    changed = {**FILES, name: FILES[name].replace("eval", "compile")}

    def changed_archive(_repository: str, _commit: str) -> bytes:
        return archive(changed)

    monkeypatch.setattr(semgrep_packs, "archive", changed_archive)
    with pytest.raises(
        ValueError,
        match="p/python at semgrep/semgrep-rules@0123 has rules that differ from the pin",
    ) as caught:
        scanned(tmp_path, SCAN)
    assert scan_unjudged(str(caught.value))


@pytest.mark.parametrize(
    "fault",
    [http.client.IncompleteRead(b"cut"), b"not an archive", OSError("network down")],
    ids=["cut-download", "broken-archive", "no-network"],
)
def test_a_cut_download_fails_the_gate_with_no_debt_record(
    tmp_path: Path,
    pinned: list[str],
    monkeypatch: pytest.MonkeyPatch,
    fault: Exception | bytes,
) -> None:
    """The runner keeps the error text, and the debt judge reads it as a scan that did not run, so an old report never passes the gate and adopt records nothing."""

    def broken(_repository: str, _commit: str) -> bytes:
        if isinstance(fault, bytes):
            return fault
        raise fault

    monkeypatch.setattr(semgrep_packs, "archive", broken)
    with pytest.raises(ValueError, match="semgrep/semgrep-rules@0123") as caught:
        scanned(tmp_path, SCAN)
    assert scan_unjudged(str(caught.value))


def test_one_fetch_builds_every_pinned_pack(tmp_path: Path, pinned: list[str]) -> None:
    pins = json.loads(semgrep_packs.PINS.read_text())
    rules = built_rules()[1:]
    pins["packs"]["p/javascript"] = {
        "sha256": hashlib.sha256(
            json.dumps(rules, sort_keys=True).encode()
        ).hexdigest(),
        "rules": IDS[1:],
    }
    semgrep_packs.PINS.write_text(json.dumps(pins))
    scanned(tmp_path, SCAN)
    command = scanned(tmp_path, [*SCAN[:4], "p/javascript", *SCAN[5:]])
    assert json.loads(config_of(command).read_text())["rules"] == rules
    assert pinned == ["semgrep/semgrep-rules@0123"]


def test_two_packs_with_the_same_rules_pass_their_rules_file_once(
    tmp_path: Path, pinned: list[str]
) -> None:
    pins = json.loads(semgrep_packs.PINS.read_text())
    pins["packs"]["p/typescript"] = pins["packs"]["p/python"]
    semgrep_packs.PINS.write_text(json.dumps(pins))
    command = scanned(tmp_path, [*SCAN[:5], "--config", "p/typescript", *SCAN[5:]])
    assert command.count("--config") == 1
    assert json.loads(config_of(command).read_text())["rules"] == built_rules()


def test_a_pack_with_every_rule_excluded_writes_no_rules_file(
    tmp_path: Path, pinned: list[str]
) -> None:
    excluded = [flag for rule in IDS for flag in ("--exclude-rule", rule)]
    command = scanned(tmp_path, [*SCAN[:3], *excluded, *SCAN[3:]])
    assert "--config" not in command
    built = semgrep_packs.pack_folder("0123").iterdir()
    assert json.dumps({"rules": []}) not in {path.read_text() for path in built}


def test_an_excluded_pack_rule_is_left_out(tmp_path: Path, pinned: list[str]) -> None:
    command = scanned(tmp_path, [*SCAN[:3], "--exclude-rule", IDS[1], *SCAN[3:]])
    assert IDS[1] not in command
    built = json.loads(config_of(command).read_text())["rules"]
    assert [rule["id"] for rule in built] == [IDS[0]]


def test_findings_from_a_pinned_pack_keep_the_registry_rule_id(
    tmp_path: Path, pinned: list[str]
) -> None:
    command = scanned(tmp_path, SCAN)
    folder = ".".join(config_of(command).parent.parts[1:])
    report = tmp_path / "semgrep.json"
    report.write_text(
        json.dumps(
            {
                "results": [
                    {"check_id": f"{folder}.{IDS[0]}", "path": "a.py"},
                    {"check_id": "agents.skills.he.semgrep.own-rule", "path": "a.py"},
                ]
            }
        )
    )
    pack_ids(command, report)
    ids = [item["check_id"] for item in json.loads(report.read_text())["results"]]
    assert ids == [IDS[0], "agents.skills.he.semgrep.own-rule"]


def test_the_store_key_of_a_pinned_pack_reads_no_network(
    tmp_path: Path, pinned: list[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """The key is the same on a runner with another temp folder."""
    command = scanned(tmp_path, SCAN)
    arguments = command[command.index("scan") + 1 :]
    first = gate_cache.rule_material(arguments, tmp_path, "1.187.0")
    assert first == gate_cache.rule_material(arguments, tmp_path, "1.187.0")
    assert first[1] == {}
    other = tmp_path / "other temp"
    other.mkdir()
    monkeypatch.setattr(tempfile, "tempdir", str(other))
    command = scanned(tmp_path, SCAN)
    assert str(other) in command[command.index("--config") + 1]
    arguments = command[command.index("scan") + 1 :]
    assert gate_cache.rule_material(arguments, tmp_path, "1.187.0") == first


def test_setup_installs_the_pin_file_with_each_template_pack() -> None:
    """The pin file sits beside Hard Eng's Semgrep rules, which setup copies into each project."""
    from conftest import SOURCE
    from update import scaffold_files

    assert semgrep_packs.PINS.relative_to(SOURCE).as_posix() in scaffold_files(SOURCE)
    packs = semgrep_packs.pins()["packs"]
    assert {"p/python", "p/javascript", "p/typescript", "p/react"} <= set(packs)


def test_parallel_scans_on_a_cold_runner_fetch_once(
    tmp_path: Path, pinned: list[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """Sibling packages run their security gates at once; the second waits for the first build."""
    fetch = semgrep_packs.archive

    def slow(repository: str, commit: str) -> bytes:
        time.sleep(0.3)
        return fetch(repository, commit)

    monkeypatch.setattr(semgrep_packs, "archive", slow)

    def scan(_index: int) -> list[str]:
        return scanned(tmp_path, SCAN)

    with ThreadPoolExecutor(2) as pool:
        commands = list(pool.map(scan, range(2)))
    assert commands[0] == commands[1]
    assert pinned == ["semgrep/semgrep-rules@0123"]


def test_a_pin_changed_at_the_same_commit_fetches_once(
    tmp_path: Path, pinned: list[str]
) -> None:
    scanned(tmp_path, SCAN)
    pins = json.loads(semgrep_packs.PINS.read_text())
    rules = built_rules()[:1]
    pins["packs"]["p/python"] = {
        "sha256": hashlib.sha256(
            json.dumps(rules, sort_keys=True).encode()
        ).hexdigest(),
        "rules": IDS[:1],
    }
    semgrep_packs.PINS.write_text(json.dumps(pins))
    scanned(tmp_path, SCAN)
    command = scanned(tmp_path, SCAN)
    assert json.loads(config_of(command).read_text())["rules"] == rules
    assert len(pinned) == 2


def test_a_failed_fetch_fails_the_other_gates_of_the_check_without_a_new_fetch(
    tmp_path: Path, pinned: list[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    """Under a lasting outage, sibling gates do not each wait out their own download time-out; the next check tries again."""
    tries: list[str] = []

    def down(repository: str, commit: str) -> bytes:
        tries.append(f"{repository}@{commit}")
        raise TimeoutError("timed out")

    monkeypatch.setattr(semgrep_packs, "archive", down)
    for _ in range(2):
        with pytest.raises(ValueError, match="timed out"):
            scanned(tmp_path, SCAN)
    assert tries == ["semgrep/semgrep-rules@0123"]
