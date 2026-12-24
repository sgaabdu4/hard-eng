import subprocess
from collections.abc import Generator
from pathlib import Path
from types import ModuleType

import gate_memory
import pytest


def isolated_runner(
    tmp_path: Path, completed_plan: str, monkeypatch: pytest.MonkeyPatch
) -> Generator[ModuleType]:
    from conftest import SOURCE, copy_product_docs, load_module

    sampler = gate_memory.Sampler(interval=0.05)
    monkeypatch.setattr(gate_memory, "SAMPLER", sampler)
    subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)
    module = load_module("runner", SOURCE / ".hooks/gate_runner.py")
    module.__dict__["ROOT"] = tmp_path
    (tmp_path / "PLAN.md").write_text(completed_plan)
    copy_product_docs(tmp_path)
    try:
        yield module
    finally:
        with sampler.lock:
            thread = sampler.thread
        if thread is not None:
            thread.join(timeout=5)
            assert not thread.is_alive()


def with_jobs(plan: str) -> str:
    """The plan with the role and job table that a plan with a screen change holds."""
    jobs = (
        "| Role | Job on the screen | Proof row |\n| --- | --- | --- |\n"
        "| Visitor | Read the account label | Observe the configured command exit |\n\n"
    )
    return plan.replace("## Sources + coverage", jobs + "## Sources + coverage")
