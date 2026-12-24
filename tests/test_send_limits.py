import json
import subprocess
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import debt
import debt_change
import debt_update
import pytest
from conftest import SOURCE, commit, configure, git
from debt import stable_rules
from debt_update import enable_send_limits
from gate_config import DEBT_FILE, Gate, Group, load_groups
from hot_paths import CI_SEND_LIMIT, RULES, rules_skipping
from project_files import KEPT, keeping
from requirement_registry import RULE_PROOFS, registry_entries
from test_debt_update import gate_update
from tool_setup import command_uv_env, managed_command

RULE = "send-limit-code-scheduled-js"
APPWRITE = 'import { Client, ID, Messaging } from "node-appwrite";\nconst messaging = new Messaging(new Client());\n'
SEND = 'await messaging.createEmail(ID.unique(), "Digest", "Ready");'
CAP = 'if (await redis.incr("daily") > 5) return;\n'
SCHEDULERS = {
    "cron": 'Deno.cron("digest", "0 * * * *", async () => {\nBODY\n});\n',
    "cron-options": 'Deno.cron("digest", "0 * * * *", {}, async () => {\nBODY\n});\n',
    "cron-named": 'async function run() {\nBODY\n}\nDeno.cron("digest", "0 * * * *", run);\n',
    "cron-inline-function": 'Deno.cron("digest", "0 * * * *", async function () {\nBODY\n});\n',
    "scheduled": "export default { async scheduled() {\nBODY\n} };\n",
    "queue": "export default { async queue() {\nBODY\n} };\n",
    "arrow": "export default { scheduled: async () => {\nBODY\n} };\n",
    "named-worker": "const handlers = { async scheduled() {\nBODY\n} };\nexport default handlers;\n",
    "wait-until": (
        "async function sendDigest(env) {\nBODY\n}\n"
        "export default { async scheduled(controller, env, ctx) {\n"
        "ctx.waitUntil(sendDigest(env));\n} };\n"
    ),
    "wait-until-named-worker": (
        "async function sendDigest(batch, env) {\nBODY\n}\n"
        "const handlers = { async queue(batch, env, execution) {\n"
        "execution.waitUntil(sendDigest(batch, env));\n} };\n"
        "export default handlers;\n"
    ),
    "entrypoint": "export default class extends WorkerEntrypoint { async scheduled() {\nBODY\n} }\n",
    "listener": 'addEventListener("queue", async () => {\nBODY\n});\n',
    "self-listener": 'self.addEventListener("scheduled", async () => {\nBODY\n});\n',
    "queue-inline-function": 'self.addEventListener("queue", async function () {\nBODY\n});\n',
}
NEAR_MISSES = {
    "push": SCHEDULERS["cron"].replace(
        "BODY", SEND.replace("createEmail", "createPush")
    ),
    "generic": SCHEDULERS["cron"].replace(
        "BODY", 'await client.messages.create({ prompt: "Digest" });'
    ),
    "stable-id": SCHEDULERS["cron"].replace(
        "BODY", SEND.replace("ID.unique()", "event.id")
    ),
    "interactive": "export default { async fetch() {\n"
    + SEND
    + "\n}, scheduled() {} };\n",
    "interactive-arrow-async": "export default { scheduled: async () => {}, fetch: async () => {\n"
    + SEND
    + "\n} };\n",
    "interactive-arrow-sync": "export default { scheduled: () => {}, fetch: () => {\n"
    + SEND.removeprefix("await ")
    + "\n} };\n",
    "interactive-listener": SCHEDULERS["listener"]
    .replace('"queue"', '"fetch"')
    .replace("BODY", SEND),
    "unregistered-handler": SCHEDULERS["cron-named"]
    .replace("BODY", SEND)
    .replace(", run);", ", anotherHandler);")
    + "async function anotherHandler() {}\n",
    "config-only": "export async function run() {\n" + SEND + "\n}\n",
    "indirect": SCHEDULERS["cron"].replace("BODY", 'await sendDigest("Ready");'),
    "worker-helper-without-wait-until": SCHEDULERS["wait-until"]
    .replace("ctx.waitUntil(sendDigest(env))", "await sendDigest(env)")
    .replace("BODY", SEND),
    "worker-wait-until-on-controller": SCHEDULERS["wait-until"]
    .replace(
        "ctx.waitUntil(sendDigest(env))", "controller.waitUntil(sendDigest(controller))"
    )
    .replace("BODY", SEND),
    "stored-count-helper": SCHEDULERS["cron"].replace(
        "BODY", "if (await overLimit()) return;\n" + SEND
    ),
    "stored-count-throw": SCHEDULERS["cron"].replace(
        "BODY", 'if (await overLimit()) throw new Error("Limit");\n' + SEND
    ),
    "stored-count-continue": SCHEDULERS["queue"].replace(
        "BODY",
        "for (const job of jobs) {\nif (await overLimit(job)) continue;\n"
        + SEND
        + "\n}",
    ),
    "stored-count-conditional-send": SCHEDULERS["cron"].replace(
        "BODY", "if (!(await overLimit())) {\n" + SEND + "\n}"
    ),
    "reserved-send-slot": SCHEDULERS["queue"].replace(
        "BODY", "if (await reserveSendSlot()) {\n" + SEND + "\n}"
    ),
    "logged-return": SCHEDULERS["cron"].replace(
        "BODY", "if (await overLimit()) { logLimit(); return; }\n" + SEND
    ),
    "logged-return-value": SCHEDULERS["cron"].replace(
        "BODY", "if (await overLimit()) { logLimit(); return false; }\n" + SEND
    ),
    "logged-throw": SCHEDULERS["cron"].replace(
        "BODY",
        'if (await overLimit()) { logLimit(); throw new Error("Limit"); }\n' + SEND,
    ),
    "logged-continue": SCHEDULERS["queue"].replace(
        "BODY",
        "for (const job of jobs) {\nif (await overLimit(job)) { logLimit(); continue; }\n"
        + SEND
        + "\n}",
    ),
}
SDK_BINDINGS = {
    "inline-messaging": (
        APPWRITE.split("const messaging", 1)[0],
        SEND.replace(
            "messaging.createEmail", "new Messaging(new Client()).createEmail"
        ),
    ),
    "appwrite": (APPWRITE.replace('"node-appwrite"', '"appwrite"'), SEND),
    "npm": (
        APPWRITE.replace('"node-appwrite"', '"npm:node-appwrite@18.0.0"'),
        SEND,
    ),
    "url": (
        APPWRITE.replace('"node-appwrite"', '"https://esm.sh/node-appwrite@18.0.0"'),
        SEND,
    ),
    "require": (
        APPWRITE.replace(
            'import { Client, ID, Messaging } from "node-appwrite";',
            'const { Client, ID, Messaging } = require("node-appwrite");',
        ),
        SEND,
    ),
    "namespace": (
        'import * as sdk from "node-appwrite";\nconst messaging = new sdk.Messaging(new sdk.Client());\n',
        SEND.replace("ID.unique()", "sdk.ID.unique()"),
    ),
    "id-alias": (
        APPWRITE.replace("{ Client, ID,", "{ Client, ID as MessageID,"),
        SEND.replace("ID.unique()", "MessageID.unique()"),
    ),
    "precomputed-id": (
        APPWRITE,
        "const id = ID.unique();\n" + SEND.replace("ID.unique()", "id"),
    ),
    "object-shorthand": (
        APPWRITE,
        'const messageId = ID.unique();\nawait messaging.createEmail({ messageId, subject: "Digest", content: "Ready" });',
    ),
}
UNCAPPED = {
    "read-without-guard": "const count = await store.read();\n" + SEND,
    "read-after-send": SEND + "\nif (await store.read() > 5) return;",
    "in-memory-guard": 'if (cache.get("daily") > 5) return;\n' + SEND,
    "conditional-return": "if (await overLimit()) { if (shouldReport) return; }\n"
    + SEND,
    "send-after-failed-reservation": "if (await reserveSendSlot()) { logSlot(); } else {\n"
    + SEND
    + "\n}",
    "send-after-rejected-count": "if (!(await overLimit())) { logSlot(); } else {\n"
    + SEND
    + "\n}",
}


def write_scheduler_cases(
    root: Path, suffix: str, source: Callable[[Path, str, bool], None]
) -> None:
    forms = dict(SCHEDULERS)
    if suffix == "ts":
        forms["satisfies"] = SCHEDULERS["scheduled"].replace(
            "};", "} satisfies ExportedHandler<Env>;"
        )
        forms["wait-until-satisfies"] = (
            SCHEDULERS["wait-until"]
            .replace(
                "scheduled(controller, env, ctx)",
                "scheduled(controller: ScheduledController, env: Env, ctx: ExecutionContext)",
            )
            .replace("} };", "} } satisfies ExportedHandler<Env>;")
        )
        forms["wait-until-named-satisfies"] = (
            SCHEDULERS["wait-until-named-worker"]
            .replace(
                "queue(batch, env, execution)",
                "queue(batch: MessageBatch, env: Env, execution: ExecutionContext)",
            )
            .replace("} };", "} } satisfies ExportedHandler<Env>;")
        )
    for name, scheduler in forms.items():
        for label, guard in (("uncapped", ""), ("capped", CAP)):
            file = root / f"{name}-{label}.{suffix}"
            content = APPWRITE + scheduler.replace("BODY", guard + SEND)
            source(file, content, not guard)
    for name, (binding, send) in SDK_BINDINGS.items():
        source(
            root / f"{name}.{suffix}",
            binding + forms["cron"].replace("BODY", send),
            True,
        )
    for name, body in UNCAPPED.items():
        source(
            root / f"{name}.{suffix}",
            APPWRITE + forms["cron"].replace("BODY", body),
            True,
        )
    for name, scheduler in NEAR_MISSES.items():
        source(root / f"{name}.{suffix}", APPWRITE + scheduler, False)
    source(
        root / f"unrelated-sdk.{suffix}",
        APPWRITE.replace('"node-appwrite"', '"some-messaging-sdk"')
        + forms["cron"].replace("BODY", SEND),
        False,
    )
    mixed = (
        "export default { async scheduled() {\n"
        + SEND
        + "\n}, async queue() {\n"
        + CAP
        + SEND
        + "\n} };\n"
    )
    source(root / f"mixed-worker.{suffix}", APPWRITE + mixed, True)


def send_limit_report(root: Path) -> Path:
    expected: set[tuple[str, int]] = set()

    def source(file: Path, content: str, flagged: bool) -> None:
        file.write_text(content)
        if flagged:
            expected.add(
                (
                    file.name,
                    next(
                        line
                        for line, text in enumerate(content.splitlines(), 1)
                        if ".createEmail(" in text
                    ),
                )
            )

    for suffix in ("js", "ts"):
        write_scheduler_cases(root, suffix, source)
    uncapped = APPWRITE + SCHEDULERS["cron"].replace("BODY", SEND)
    for folder in ("tests", "dist"):
        (root / folder).mkdir()
        source(root / folder / "jobs.ts", uncapped, False)
    source(root / "generated.ts", uncapped, False)
    report = root / "send-limit.json"
    pack = rules_skipping(
        ["/generated.ts"], root, rule_file=RULES.with_name("send-limit.yaml")
    )
    command = managed_command(
        [
            "semgrep",
            "scan",
            "--config",
            pack,
            "--error",
            "--json",
            "--metrics=off",
            "--disable-version-check",
            "--output",
            str(report),
            ".",
        ],
        root,
    )
    run = subprocess.run(
        command,
        cwd=root,
        env=command_uv_env(command),
        capture_output=True,
        text=True,
        timeout=900,
        check=False,
    )
    assert run.returncode == 1, run.stdout + run.stderr
    evidence = json.loads(report.read_text())
    assert not evidence["errors"]
    assert {stable_rules(result["check_id"]) for result in evidence["results"]} == {
        f"agents.skills.he.semgrep.{RULE}"
    }
    assert {
        (result["path"], result["start"]["line"]) for result in evidence["results"]
    } == expected
    return report


def test_send_limit_is_a_registered_check() -> None:
    """HE-SEND-LIMIT: the requirement owns the native scanner proof."""
    entries, errors = registry_entries(SOURCE)
    assert not errors
    assert entries["HE-SEND-LIMIT"][0] == "check"
    assert RULE_PROOFS["HE-SEND-LIMIT"] == (
        ".hooks/scan_findings.py::semgrep_findings",
        "tests/test_rule_proofs.py::uncapped_send",
    )


def test_only_a_scan_with_send_limits_can_clear_its_debt(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    check: Gate = {
        "name": "security",
        "role": "security",
        "command": ["semgrep", "scan"],
    }
    group: Group = {"path": ".", "checks": [check]}
    key = f"agents.skills.he.semgrep.{RULE} jobs.ts {SEND}"
    recorded = Counter({key: 1})
    fixed: list[Counter[str]] = []

    def load(_root: Path) -> dict[str, Counter[str]]:
        return {"./security": recorded}

    def keeps_gate(_root: Path, _key: str) -> bool:
        return False

    def record_fixed(
        _root: Path, _group: Group, _gate: Gate, lines: Counter[str]
    ) -> bool:
        fixed.append(lines)
        return True

    monkeypatch.setattr(debt, "load", load)
    monkeypatch.setattr(debt, "judge_keeps_gate", keeps_gate)
    monkeypatch.setattr(debt_change, "fixed_line_problem", record_fixed)
    with keeping("references"):
        assert debt.judge(tmp_path, group, check, False, "") is False
        assert fixed == []
        assert recorded == {key: 1}
        monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(tmp_path))
        enable_send_limits(tmp_path)
        assert CI_SEND_LIMIT not in KEPT["references"]
        monkeypatch.delenv("HARD_ENG_ONE_COMMIT")
        enable_send_limits(tmp_path)
        assert debt.judge(tmp_path, group, check, False, "") is True
        assert fixed == [debt.by_form(recorded)]


def test_update_records_send_limit_debt_and_ci_verifies_exact_findings(
    runner: ModuleType, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    base = gate_update(
        runner, tmp_path, monkeypatch, "print('clean')", ["semgrep", "scan", "."]
    )
    config_path = tmp_path / "hard-eng.gates.json"
    config = json.loads(config_path.read_text())
    config["shared"][0].update(
        name="security",
        role="security",
        report={"type": "semgrep", "path": "report.json"},
    )
    config_path.write_text(json.dumps(config))
    git(tmp_path, "commit", "-qam", "Update Hard Eng to b", "--amend")
    report = tmp_path / "report.json"
    message = "HE-SEND-LIMIT: Read a stored send count before sending, or use a stable event ID."
    remaining = ["jobs.ts"]

    def report_findings(*paths: str) -> None:
        report.write_text(
            json.dumps(
                {
                    "results": [
                        {
                            "path": path,
                            "start": {"line": 5},
                            "check_id": f"hard-eng-rules.{RULE}",
                            "extra": {"message": message, "lines": SEND},
                        }
                        for path in paths
                    ]
                }
            )
        )

    def run(groups: list[Group], _timeout: float, _related: str | None) -> bool:
        assert CI_SEND_LIMIT in KEPT["references"]
        assert [gate["name"] for group in groups for gate in group["checks"]] == [
            "security"
        ]
        report_findings(*remaining)
        runner.FAILED_GATES[:] = ["./security"] if remaining else []
        runner.OUTPUTS["./security"] = ""
        return bool(remaining)

    monkeypatch.setattr(runner, "run_gates", run)
    assert runner.adopt(update=True) == 0
    [recorded] = json.loads((tmp_path / DEBT_FILE).read_text())["gates"]["./security"]
    assert recorded == f"agents.skills.he.semgrep.{RULE} jobs.ts {SEND}"
    git(tmp_path, "add", "--", DEBT_FILE)
    git(tmp_path, "commit", "-q", "--amend", "--no-edit", "--only", "--", DEBT_FILE)
    groups = load_groups(tmp_path)
    found = {"./security"}, {"./security": ""}
    with keeping("references"):
        KEPT["references"][CI_SEND_LIMIT] = True
        assert debt_update.judge_update(tmp_path, base, (groups, groups), found) == 0
        report_findings("jobs.ts", "new-jobs.ts")
        with pytest.raises(ValueError, match="lacks 1 it finds"):
            debt_update.judge_update(tmp_path, base, (groups, groups), found)
        report_findings()
        with pytest.raises(ValueError, match="holds 1 line a fresh scan does not find"):
            debt_update.judge_update(tmp_path, base, (groups, groups), (set(), {}))

    remaining.clear()
    assert runner.adopt(update=True) == 0
    record = debt.load_record(tmp_path)
    assert record is None or not record.gates


@pytest.mark.parametrize("ci", ["GITHUB_ACTIONS", "GITLAB_CI"])
@pytest.mark.parametrize(
    ("source", "content", "expected"),
    [("scheduler.ts", "export {}\n", 1), ("scheduler.py", "value = 1\n", 0)],
)
def test_only_ci_adds_the_send_limit_rule_to_the_security_scan(
    runner: ModuleType,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    ci: str,
    source: str,
    content: str,
    expected: int,
) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)
    monkeypatch.delenv("GITLAB_CI", raising=False)
    monkeypatch.delenv("CI", raising=False)

    def skip_setup(*_args: object, **_kwargs: object) -> None:
        return None

    monkeypatch.setattr(runner, "judge_settings", skip_setup)
    monkeypatch.setattr(runner, "provision_tools", skip_setup)
    configure(
        tmp_path,
        [
            {
                "name": "security",
                "role": "security",
                "command": ["semgrep", "scan", "."],
            },
        ],
    )
    (tmp_path / source).write_text(content)
    git(tmp_path, "config", "user.name", "Send Limit Fixture")
    git(tmp_path, "config", "user.email", "fixture@example.invalid")
    commit(tmp_path, "configure security")
    selected: list[tuple[int, list[Path]]] = []

    def run(
        groups: list[Group],
        timeout: float,
        _related: str | None,
    ) -> bool:
        [(group, gate)] = [
            (group, gate) for group in groups for gate in group["checks"]
        ]
        command = runner.prepare_command(group, gate, timeout, groups)
        configs = [
            tmp_path / command[index + 1]
            for index, word in enumerate(command)
            if word == "--config"
        ]
        selected.append(
            (
                command.count("scan"),
                [path for path in configs if RULE in path.read_text()],
            )
        )
        return False

    monkeypatch.setattr(runner, "run_gates", run)
    assert runner.check(full=True, verify_plan=False) == 0
    assert selected[-1] == (1, [])
    monkeypatch.setenv(ci, "true")
    assert runner.check(full=True, verify_plan=False) == 0
    invocations, configs = selected[-1]
    assert invocations == 1
    assert len(configs) == expected
    monkeypatch.setenv("HARD_ENG_ONE_COMMIT", str(tmp_path))
    assert runner.check(full=True, verify_plan=False) == 0
    assert selected[-1] == (1, [])
    monkeypatch.delenv(ci)
    monkeypatch.delenv("HARD_ENG_ONE_COMMIT")
    assert runner.check(full=True, verify_plan=False) == 0
    assert selected[-1] == (1, [])
