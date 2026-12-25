"""The planned cost. It is an estimate from small measured tasks and public prices, not a bill."""

from __future__ import annotations

import json
from pathlib import Path

PRICES = Path(__file__).resolve().parent / "prices.json"


def load() -> dict:
    return json.loads(PRICES.read_text(encoding="utf-8"))


def _shape(arm: str, per_run: dict) -> dict:
    """An arm with no numbers of its own counts as the largest one."""
    return per_run.get(arm) or max(per_run.values(), key=lambda one: one["context_tokens"] * one["requests"])


def run_tokens(arm: str) -> dict:
    """The end context is written to the cache once and read again at each later request."""
    shape = _shape(arm, load()["per_run"])
    return {
        "cache_write": shape["context_tokens"],
        "cache_read": shape["context_tokens"] * (shape["requests"] - 1),
        "output": shape["output_tokens"],
    }


def run_cost(arm: str) -> float:
    price = load()["usd_per_million_tokens"]
    return sum(count * price[kind] for kind, count in run_tokens(arm).items()) / 1_000_000


def plan(tasks: int, arms: list[str], reps: int) -> str:
    prices = load()
    many = lambda count, word: f"{count} {word}{'' if count == 1 else 's'}"
    head = f"{many(tasks, 'task')} x {many(len(arms), 'arm')} x {many(reps, 'run')} = {many(tasks * len(arms) * reps, 'run')}"
    lines = [head, ""]
    total = 0.0
    for arm in arms:
        count = tasks * reps
        cost = count * run_cost(arm)
        total += cost
        tokens = sum(run_tokens(arm).values())
        lines.append(f"{arm:12} {count:4} runs, about {tokens:>9,} tokens and ${run_cost(arm):.2f} each: ${cost:,.2f}")
    lines += [
        "",
        f"Total: about ${total:,.0f}. This is an estimate, not a bill.",
        f"Prices of {prices['model']} from {prices['price_source']} on {prices['price_date']}.",
        f"Tokens from the {prices['token_source']} ({prices['token_date']}).",
        "Real runs can cost several times more: longer tasks, reviews, stops and helper agents.",
    ]
    return "\n".join(lines)
