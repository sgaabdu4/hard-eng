"""The regression proofs that a check owes, and the recap of every failure of a failed check (#1634)."""

from dataclasses import dataclass, field

from gate_config import Gate, Group
from gate_schedule import CI_LEAVES
from gate_times import gate_key

NO_OWNER = "no tests gate of this check runs tests at its path in its language"
SWIFT_LOCK = (
    "its fix changes Podfile.lock or Package.resolved, and Hard Eng does not run "
    "a Swift test before such a fix"
)
PASSES = "a check in which it passes proves it"
LOCKFILE = f"a lockfile gate failed in this check; {PASSES}"
Candidate = tuple[str, str, str, frozenset[str], str]
Others = tuple[list[str], list[str], list[str], list[str], bool]
BLOCK = "Hard Eng: every failure of this run"
GATE, FAULT, RULE, PROOF, SKIP = LABELS = (
    "gate failed: ",
    "plan fault: ",
    "rule refusal: ",
    "regression proof failed: ",
    "plan test skipped: ",
)
EDITS = "a gate changed pushed files"
UPDATE = "the update judgement of this Hard Eng update failed; its findings are above"


@dataclass
class Tally:
    owed: dict[str, dict[tuple[str, str, str], str]] = field(default_factory=dict)
    ran: int = 0

    def owe(self, reason: str, cand: Candidate) -> None:
        path, leaf, node, _, fix = cand
        self.owed.setdefault(reason, {})[(path, node, fix)] = f"{path}::{leaf}"

    def report(self, failed: int) -> None:
        for reason, names in self.owed.items():
            shown = ", ".join(f"`{name}`" for name in names.values())
            print(f"Hard Eng: regression proof owed: {reason}: {shown}.", flush=True)
        owed = len({key for names in self.owed.values() for key in names})
        if self.ran or owed:
            print(
                f"Hard Eng: regression proofs: {self.ran - failed} proved, "
                f"{failed} failed, {owed} owed.",
                flush=True,
            )


def no_gate() -> str:
    if CI_LEAVES.is_set():
        return "this check left its tests gates to CI; the CI run proves it"
    return "no tests gate ran in this check"


def no_head(owners: list[tuple[Group, Gate]]) -> str:
    keys = ", ".join(gate_key(group, gate, None) for group, gate in owners)
    held = f"report of its tests gate {keys} holds"
    if len(owners) > 1:
        held = f"reports of its tests gates {keys} hold"
    return f"the {held} no passing result for it from this check"


def no_parent(fix: str) -> str:
    return f"its fix commit {fix[:12]} has no parent commit"


def blocked(why: str, group: Group, gate: Gate) -> str:
    key = gate_key(group, gate, None)
    language = group.get("language")
    part = gate.get("part")
    if why == "language" and language:
        return f"Hard Eng has no run before the fix for {language} tests of {key}"
    if why == "language":
        return f"the group of its tests gate {key} names no language"
    if why == "shard" and part:
        return f"its tests gate {key} runs in shard {part}; the job of shard {part} proves it"
    if why == "shard":
        return f"its tests gate {key} does not run in this shard job"
    if why == "install":
        return (
            f"the install or code generation of {group['path']} failed in this check; "
            "a check after it passes proves it"
        )
    if why == "gate":
        return f"its tests gate {key} failed in this check; {PASSES}"
    return (
        f"its tests gate {key} starts no test runner that Hard Eng can run on the "
        "code before the fix"
    )


def _first(text: str) -> str:
    return (text.strip().splitlines() or [""])[0]


def recap(gates: list[str], others: Others | None) -> str:
    late, rules, red, skipped, edits = others or ([], [], [], [], False)
    lines = [GATE + name for name in sorted(gates)]
    lines += [FAULT + _first(text) for text in late]
    lines += [RULE + _first(text) for text in rules]
    lines += [PROOF + _first(text) for text in red]
    lines += [SKIP + name for name in skipped]
    lines += [EDITS] if edits else []
    lines = lines or [UPDATE]
    print(f"{BLOCK} ({len(lines)}):")
    print("\n".join(f"  {line}" for line in lines))
    where = f" in {', '.join(sorted(gates))}" if gates else ""
    more = len(lines) - len(gates)
    if more == 1:
        return f"{where}; 1 failure that is not a gate is listed above"
    return (
        f"{where}; {more} failures that are not gates are listed above"
        if more
        else where
    )
