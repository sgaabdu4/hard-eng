"""AI SDK stacked retries: clients with retries left on beside a custom retry loop fail."""

from pathlib import Path

import pytest
from conftest import init
from whole_project import validate_whole_project


def project(tmp_path: Path, files: dict[str, str]) -> Path:
    root = tmp_path / "project"
    init(root)
    for name, content in files.items():
        target = root / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(content, encoding="utf-8")
    return root


def test_python_and_js_ai_sdk_stacked_retries_are_flagged_and_safe_forms_pass(
    tmp_path: Path,
) -> None:
    bad_py = """from openai import OpenAI
from tenacity import retry, stop_after_attempt

client = OpenAI()


@retry(stop=stop_after_attempt(3))
def classify(text: str) -> object:
    return client.responses.create(model="gpt-5-mini", input=text)
"""
    bad_py_loop = """import anthropic

client = anthropic.Anthropic(max_retries=2)


def check_item(text: str) -> object:
    for _ in range(3):
        try:
            return client.messages.create(model="claude-sonnet", messages=[{"role": "user", "content": text}])
        except RuntimeError:
            continue
    raise RuntimeError("exhausted")
"""
    bad_ts = """import OpenAI from "openai";
import pRetry from "p-retry";

const client = new OpenAI({ apiKey: process.env.OPENAI_API_KEY });

export async function run(input: string) {
  return pRetry(() => client.responses.create({ model: "gpt-5-mini", input }));
}
"""
    bad_ts_loop = """import Anthropic from "@anthropic-ai/sdk";

const client = new Anthropic();

export async function ask(prompt: string) {
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      return await client.messages.create({ model: "claude-sonnet", max_tokens: 64, messages: [] });
    } catch (error) {
      if (attempt === 2) throw error;
    }
  }
}
"""
    root = project(
        tmp_path,
        {
            "src/classify.py": bad_py,
            "src/check.py": bad_py_loop,
            "src/run.ts": bad_ts,
            "src/ask.ts": bad_ts_loop,
        },
    )
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    message = str(error.value)
    assert "src/classify.py:4" in message
    assert "src/check.py:3" in message
    assert "src/run.ts:4" in message
    assert "src/ask.ts:3" in message


def test_safe_ai_sdk_patterns_and_unrelated_retry_loops_pass(tmp_path: Path) -> None:
    ok_py_zero = """from openai import OpenAI
from tenacity import retry

client = OpenAI(max_retries=0)


@retry()
def classify(text: str) -> object:
    return client.responses.create(model="gpt-5-mini", input=text)
"""
    ok_py_kwargs = """from openai import OpenAI
from tenacity import retry

opts = {"max_retries": 0}
client = OpenAI(**opts)


@retry()
def classify(text: str) -> object:
    return client.responses.create(model="gpt-5-mini", input=text)
"""
    ok_py_no_retry = """from openai import OpenAI

client = OpenAI()


def classify_all(items: list[str]) -> list[object]:
    results: list[object] = []
    for item in items:
        try:
            results.append(client.responses.create(model="gpt-5-mini", input=item))
        except RuntimeError:
            results.append(None)
    return results
"""
    ok_py_unrelated_retry = """from openai import OpenAI
from tenacity import retry

client = OpenAI()


@retry()
def fetch_db() -> str:
    return "row"


def classify(text: str) -> object:
    return client.responses.create(model="gpt-5-mini", input=text)
"""
    ok_py_reraise_loop = """from openai import OpenAI

client = OpenAI()


def once(text: str) -> object:
    for _ in range(2):
        try:
            return client.responses.create(model="gpt-5-mini", input=text)
        except RuntimeError:
            raise
    return None
"""
    ok_ts_zero = """import OpenAI from "openai";
import pRetry from "p-retry";

const client = new OpenAI({ apiKey: "k", maxRetries: 0 });

export async function run(input: string) {
  return pRetry(() => client.responses.create({ model: "gpt-5-mini", input }));
}
"""
    ok_ts_spread = """import OpenAI from "openai";
import pRetry from "p-retry";

const opts = { maxRetries: 0 };
const client = new OpenAI({ ...opts });

export async function run(input: string) {
  return pRetry(() => client.responses.create({ model: "gpt-5-mini", input }));
}
"""
    ok_ts_item_loop = """import OpenAI from "openai";

const client = new OpenAI();

export async function runAll(items: string[]) {
  for (const item of items) {
    try {
      await client.responses.create({ model: "gpt-5-mini", input: item });
    } catch (error) {
      console.error(error);
    }
  }
}
"""
    root = project(
        tmp_path,
        {
            "src/ok_zero.py": ok_py_zero,
            "src/ok_kwargs.py": ok_py_kwargs,
            "src/ok_no_retry.py": ok_py_no_retry,
            "src/ok_unrelated.py": ok_py_unrelated_retry,
            "src/ok_reraise.py": ok_py_reraise_loop,
            "src/ok_zero.ts": ok_ts_zero,
            "src/ok_spread.ts": ok_ts_spread,
            "src/ok_items.ts": ok_ts_item_loop,
            "tests/test_ai_fixture.py": (
                "from openai import OpenAI\nfrom tenacity import retry\n"
                "client = OpenAI()\n@retry()\ndef f():\n    return client.responses.create()\n"
            ),
        },
    )
    validate_whole_project(root)


def test_ai_sdk_edge_cases_cover_backoff_helpers_namespace_imports_and_rethrow(
    tmp_path: Path,
) -> None:
    bad_backoff_helper = """import backoff
from openai import AsyncOpenAI

client = AsyncOpenAI()


async def _call(text: str) -> object:
    return await client.responses.create(model="gpt-5-mini", input=text)


@backoff.on_exception(backoff.expo, RuntimeError, max_tries=3)
async def run(text: str) -> object:
    return await _call(text)
"""
    bad_js_ns = """import * as openai from "openai";
import retry from "async-retry";

const client = new openai.OpenAI();

export async function run(input: string) {
  return retry(() => client.responses.create({ model: "gpt-5-mini", input }));
}
"""
    ok_js_rethrow = """import OpenAI from "openai";

const client = new OpenAI();

export async function runOnce(input: string) {
  for (let i = 0; i < 2; i++) {
    try {
      return await client.responses.create({ model: "gpt-5-mini", input });
    } catch (err) {
      throw err;
    }
  }
}
"""
    ok_py_var_retries = """from openai import OpenAI
from tenacity import retry

LIMIT = 0
client = OpenAI(max_retries=LIMIT)


@retry()
def run(text: str) -> object:
    return client.responses.create(model="gpt-5-mini", input=text)
"""
    root = project(
        tmp_path,
        {
            "src/backoff_helper.py": bad_backoff_helper,
            "src/ns.ts": bad_js_ns,
            "src/rethrow.ts": ok_js_rethrow,
            "src/var_retries.py": ok_py_var_retries,
        },
    )
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    message = str(error.value)
    assert "src/backoff_helper.py:4" in message
    assert "src/ns.ts:4" in message
    assert "src/rethrow.ts" not in message
    assert "src/var_retries.py" not in message


def test_python_retries_are_judged_per_client_and_a_handler_that_continues_retries(
    tmp_path: Path,
) -> None:
    two_clients = """from openai import OpenAI
from tenacity import retry

quick_client = OpenAI()
batch_client = OpenAI()


def quick(text: str) -> object:
    return quick_client.responses.create(model="gpt-5-mini", input=text)


def batch_call(text: str) -> object:
    return batch_client.responses.create(model="gpt-5-mini", input=text)


@retry()
def batch(text: str) -> object:
    return batch_call(text)
"""
    continue_then_raise = """import time

from openai import OpenAI

client = OpenAI()


def ask(text: str) -> object:
    for attempt in range(3):
        try:
            return client.responses.create(model="gpt-5-mini", input=text)
        except TimeoutError:
            if attempt < 2:
                time.sleep(1)
                continue
            raise
"""
    nested_continue = """from openai import OpenAI

client = OpenAI()


def ask(text: str, notes: list[str]) -> object:
    for _ in range(3):
        try:
            return client.responses.create(model="gpt-5-mini", input=text)
        except TimeoutError:
            for note in notes:
                if not note:
                    continue
                print(note)
            raise
"""
    root = project(
        tmp_path,
        {
            "src/two.py": two_clients,
            "src/attempts.py": continue_then_raise,
            "src/nested.py": nested_continue,
        },
    )
    with pytest.raises(ValueError) as error:
        validate_whole_project(root)
    message = str(error.value)
    assert "src/two.py:5" in message
    assert "src/two.py:4" not in message
    assert "src/attempts.py:5" in message
    assert "src/nested.py" not in message
