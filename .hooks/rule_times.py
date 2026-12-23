"""How long each rule of the whole-project scan took."""

import time


class RuleTimes:
    """The seconds that each rule of the pass took; `lap` ends a rule and starts the next one."""

    def __init__(self) -> None:
        self.seconds: dict[str, float] = {}
        self.last = time.perf_counter()

    def lap(self, header: str, hits: list[str]) -> tuple[str, list[str]]:
        now, rule = time.perf_counter(), header.partition(":")[0]
        self.seconds[rule] = self.seconds.get(rule, 0.0) + now - self.last
        self.last = now
        return header, hits

    def line(self) -> str:
        slowest = sorted(self.seconds.items(), key=lambda item: -item[1])
        rules = ", ".join(f"{rule} {seconds:.3f}s" for rule, seconds in slowest)
        return (
            f"Whole-project rules; elapsed {sum(self.seconds.values()):.3f}s: {rules}"
        )
